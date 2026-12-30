// Made by Nordan
use crate::target::Target;
use crate::{Error, Result};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

fn io_error(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |error| Error::io(path.display().to_string(), error)
}

fn image_error(path: &Path) -> impl Fn(image::ImageError) -> Error + '_ {
    move |error| Error::Invalid(format!("{}: {error}", path.display()))
}

pub fn check_size(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::Reason(crate::text::Reason::InvalidInput));
    }
    if width.max(height) > 32_768 || u64::from(width) * u64::from(height) > 40_000_000 {
        return Err(Error::Reason(crate::text::Reason::TooLarge));
    }
    Ok(())
}

fn invalid(error: impl std::fmt::Display) -> Error {
    Error::Invalid(error.to_string())
}

fn svg(source: &Path) -> Result<image::DynamicImage> {
    use resvg::{tiny_skia, usvg};
    if source.metadata().map_err(io_error(source))?.len() > crate::svg::MAX_BYTES {
        return Err(Error::Reason(crate::text::Reason::TooLarge));
    }
    let xml = std::fs::read_to_string(source).map_err(io_error(source))?;
    static OPTIONS: std::sync::LazyLock<usvg::Options<'static>> = std::sync::LazyLock::new(|| {
        let mut options = usvg::Options::default();
        // Keep image references inside the SVG and load system fonts once per batch.
        options.image_href_resolver.resolve_string = Box::new(|_, _| None);
        options.fontdb_mut().load_system_fonts();
        options
    });
    let tree = usvg::Tree::from_str(&xml, &OPTIONS).map_err(invalid)?;
    let size = tree.size().to_int_size();
    let (width, height) = (size.width(), size.height());
    check_size(width, height)?;
    let mut pixels = tiny_skia::Pixmap::new(width, height)
        .ok_or(Error::Reason(crate::text::Reason::TooLarge))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    let mut image = image::RgbaImage::from_raw(width, height, pixels.take())
        .ok_or(Error::Reason(crate::text::Reason::InvalidInput))?;
    for pixel in image.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for c in &mut pixel.0[..3] {
                *c = ((u16::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    Ok(image.into())
}

fn texture(source: &Path) -> Result<image::DynamicImage> {
    let file = BufReader::new(File::open(source).map_err(io_error(source))?);
    let mut decoder = dds::Decoder::new(file).map_err(invalid)?;
    if !decoder.layout().is_texture() {
        return Err(Error::Reason(crate::text::Reason::Unsupported));
    }
    let size = decoder.main_size();
    check_size(size.width, size.height)?;
    let mut image = image::RgbaImage::new(size.width, size.height);
    let view = dds::ImageViewMut::new(&mut image, size, dds::ColorFormat::RGBA_U8)
        .ok_or(Error::Reason(crate::text::Reason::InvalidInput))?;
    decoder.read_surface(view).map_err(invalid)?;
    Ok(image.into())
}

pub fn convert(source: &Path, output: &Path, target: Target) -> Result<bool> {
    use image::{DynamicImage, ImageDecoder, ImageFormat};
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext == target.value() {
        return Err(Error::Already(target));
    }
    if ext == "svg" {
        return encode(svg(source)?, output, target);
    }
    if ext == "dds" {
        return encode(texture(source)?, output, target);
    }
    let Ok(mut reader) =
        image::ImageReader::open(source).and_then(image::ImageReader::with_guessed_format)
    else {
        return Ok(false);
    };
    if ext == "cur" {
        reader.set_format(ImageFormat::Ico);
    }
    let Some(format) = reader.format() else {
        return Ok(false);
    };
    let same = matches!(
        (format, target),
        (ImageFormat::Png, Target::Png)
            | (ImageFormat::Jpeg, Target::Jpg)
            | (ImageFormat::WebP, Target::Webp)
            | (ImageFormat::Bmp, Target::Bmp)
            | (ImageFormat::Tiff, Target::Tiff)
            | (ImageFormat::Gif, Target::Gif)
            | (ImageFormat::Ico, Target::Ico)
            | (ImageFormat::Qoi, Target::Qoi)
            | (ImageFormat::Avif, Target::Avif)
    );
    if same && ext != "cur" {
        return Err(Error::Already(target));
    }
    if format == ImageFormat::Gif
        && matches!(target, Target::Gif | Target::Webp)
        && animated_gif(source)
    {
        return Err(Error::Reason(crate::text::Reason::Animation));
    }
    let mut decoder = match reader.into_decoder() {
        Ok(decoder) => decoder,
        Err(_) => return Ok(false),
    };
    if target == Target::Svg {
        let (width, height) = decoder.dimensions();
        check_size(width, height)?;
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(image_error(source))?;
    picture.apply_orientation(orientation);
    encode(picture, output, target)
}

pub fn encode(picture: image::DynamicImage, output: &Path, target: Target) -> Result<bool> {
    use image::DynamicImage;
    let file = File::create(output).map_err(io_error(output))?;
    let mut writer = BufWriter::new(file);
    let fail = image_error(output);
    let alpha = picture.color().has_alpha();
    match target {
        Target::Png => {
            let picture = match picture {
                DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_) => {
                    DynamicImage::ImageRgba16(picture.to_rgba16())
                }
                other => other,
            };
            picture
                .write_with_encoder(image::codecs::png::PngEncoder::new(&mut writer))
                .map_err(fail)?;
        }
        Target::Jpg => {
            let flat = flatten_on_white(&picture);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 90)
                .encode_image(&flat)
                .map_err(fail)?;
        }
        Target::Bmp | Target::Tiff | Target::Webp => {
            let picture = if alpha {
                DynamicImage::ImageRgba8(picture.to_rgba8())
            } else {
                DynamicImage::ImageRgb8(picture.to_rgb8())
            };
            match target {
                Target::Bmp => {
                    picture.write_with_encoder(image::codecs::bmp::BmpEncoder::new(&mut writer))
                }
                Target::Tiff => {
                    picture.write_with_encoder(image::codecs::tiff::TiffEncoder::new(&mut writer))
                }
                _ => picture.write_with_encoder(image::codecs::webp::WebPEncoder::new_lossless(
                    &mut writer,
                )),
            }
            .map_err(fail)?;
        }
        Target::Gif => {
            let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut writer, 10);
            encoder
                .encode_frame(image::Frame::new(picture.to_rgba8()))
                .map_err(fail)?;
        }
        Target::Ico | Target::Cur => {
            let icon = if picture.width() > 256 || picture.height() > 256 {
                picture.resize(256, 256, image::imageops::FilterType::Lanczos3)
            } else {
                picture
            };
            let mut bytes = Vec::new();
            icon.to_rgba8()
                .write_with_encoder(image::codecs::ico::IcoEncoder::new(&mut bytes))
                .map_err(fail)?;
            if target == Target::Cur {
                // A single PNG cursor shares the ICO layout. Type 2 uses
                // the two WORDs at offset 10 for the pointer hotspot.
                bytes[2..4].copy_from_slice(&2u16.to_le_bytes());
                bytes[10..14].fill(0);
            }
            writer.write_all(&bytes).map_err(io_error(output))?;
        }
        Target::Tga => picture
            .to_rgba8()
            .write_with_encoder(image::codecs::tga::TgaEncoder::new(&mut writer))
            .map_err(fail)?,
        Target::Dds => {
            let rgba = picture.to_rgba8();
            let size = dds::Size::new(rgba.width(), rgba.height());
            let format = dds::Format::R8G8B8A8_UNORM;
            let header = dds::header::Header::new_image(size.width, size.height, format);
            let mut encoder = dds::Encoder::new(&mut writer, format, &header).map_err(invalid)?;
            let view = dds::ImageView::new(&rgba, size, dds::ColorFormat::RGBA_U8)
                .ok_or(Error::Reason(crate::text::Reason::InvalidInput))?;
            encoder.write_surface(view).map_err(invalid)?;
            encoder.finish().map_err(invalid)?;
        }
        Target::Ppm | Target::Pgm | Target::Pbm | Target::Pam => {
            use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding::Binary};
            let encoder = PnmEncoder::new(&mut writer);
            match target {
                Target::Pam => picture
                    .to_rgba8()
                    .write_with_encoder(encoder.with_subtype(PnmSubtype::ArbitraryMap)),
                Target::Ppm => flatten_on_white(&picture)
                    .write_with_encoder(encoder.with_subtype(PnmSubtype::Pixmap(Binary))),
                _ => {
                    let mut gray =
                        image::DynamicImage::ImageRgb8(flatten_on_white(&picture)).into_luma8();
                    let subtype = if target == Target::Pbm {
                        for value in gray.as_mut() {
                            *value = u8::from(*value >= 128);
                        }
                        PnmSubtype::Bitmap(Binary)
                    } else {
                        PnmSubtype::Graymap(Binary)
                    };
                    gray.write_with_encoder(encoder.with_subtype(subtype))
                }
            }
            .map_err(fail)?;
        }
        Target::Hdr => picture
            .to_rgb32f()
            .write_with_encoder(image::codecs::hdr::HdrEncoder::new(&mut writer))
            .map_err(fail)?,
        Target::Exr => picture
            .to_rgba32f()
            .write_with_encoder(image::codecs::openexr::OpenExrEncoder::new(&mut writer))
            .map_err(fail)?,
        Target::Ff => picture
            .to_rgba16()
            .write_with_encoder(image::codecs::farbfeld::FarbfeldEncoder::new(&mut writer))
            .map_err(fail)?,
        Target::Svg => writer
            .write_all(crate::svg::trace(picture)?.as_bytes())
            .map_err(io_error(output))?,
        Target::Pdf => crate::pdf::encode(&mut writer, flatten_on_white(&picture))?,
        Target::Qoi => image::DynamicImage::ImageRgba8(picture.to_rgba8())
            .write_with_encoder(image::codecs::qoi::QoiEncoder::new(&mut writer))
            .map_err(fail)?,
        Target::Avif => image::DynamicImage::ImageRgba8(picture.to_rgba8())
            .write_with_encoder(image::codecs::avif::AvifEncoder::new_with_speed_quality(
                &mut writer,
                6,
                80,
            ))
            .map_err(fail)?,
        _ => return Ok(false),
    }
    writer.flush().map_err(io_error(output))?;
    Ok(true)
}

fn animated_gif(path: &Path) -> bool {
    use image::AnimationDecoder;
    let Ok(file) = File::open(path) else {
        return false;
    };
    image::codecs::gif::GifDecoder::new(BufReader::new(file))
        .is_ok_and(|decoder| decoder.into_frames().take(2).count() > 1)
}

/// JPEG has no transparency; see-through pixels go on white, as viewers show them.
fn flatten_on_white(picture: &image::DynamicImage) -> image::RgbImage {
    if !picture.color().has_alpha() {
        return picture.to_rgb8();
    }
    let rgba = picture.to_rgba8();
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend = |channel: u8| {
            ((u32::from(channel) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8
        };
        image::Rgb([blend(r), blend(g), blend(b)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn convert_to(source: &Path, target: Target) -> std::path::PathBuf {
        let out = source.with_extension(format!("out.{}", target.extension()));
        assert!(convert(source, &out, target).unwrap());
        out
    }
    #[test]
    fn pictures_convert_and_keep_their_size() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("p.png");
        let picture = image::RgbaImage::from_fn(300, 120, |x, _| {
            image::Rgba([(x % 256) as u8, 40, 200, if x < 150 { 0 } else { 255 }])
        });
        picture.save(&png).unwrap();
        for target in [
            Target::Jpg,
            Target::Webp,
            Target::Bmp,
            Target::Tiff,
            Target::Gif,
            Target::Ico,
            Target::Qoi,
        ] {
            let output = convert_to(&png, target);
            let back = image::open(&output).unwrap();
            let expected = if target == Target::Ico {
                (256, 102)
            } else {
                (300, 120)
            };
            assert_eq!((back.width(), back.height()), expected, "{target:?}");
        }
        let jpg = png.with_extension("out.jpg");
        let back = image::open(&jpg).unwrap().to_rgb8();
        assert!(back.get_pixel(10, 10).0.iter().all(|c| *c > 240));
        let back = image::open(convert_to(&jpg, Target::Png)).unwrap();
        assert_eq!((back.width(), back.height()), (300, 120));
    }
    #[test]
    fn avif_encoding_writes_the_expected_dimensions() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("p.png");
        image::RgbImage::new(32, 24).save(&p).unwrap();
        let bytes = std::fs::read(convert_to(&p, Target::Avif)).unwrap();
        assert_eq!(&bytes[4..12], b"ftypavif");
        let at = bytes.windows(4).position(|w| w == b"ispe").unwrap();
        assert_eq!(
            u32::from_be_bytes(bytes[at + 8..at + 12].try_into().unwrap()),
            32
        );
        assert_eq!(
            u32::from_be_bytes(bytes[at + 12..at + 16].try_into().unwrap()),
            24
        );
    }
    #[test]
    fn exif_orientation_is_applied() {
        let dir = tempfile::tempdir().unwrap();
        let jpg = dir.path().join("turned.jpg");
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode_image(&image::RgbImage::new(40, 20))
            .unwrap();
        let mut exif =
            b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        let mut segment = vec![0xff, 0xe1];
        segment.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        segment.append(&mut exif);
        bytes.splice(2..2, segment);
        std::fs::write(&jpg, bytes).unwrap();
        let back = image::open(convert_to(&jpg, Target::Png)).unwrap();
        assert_eq!((back.width(), back.height()), (20, 40));
    }
    #[test]
    fn rejects_animation_and_same_format() {
        let dir = tempfile::tempdir().unwrap();
        let gif = dir.path().join("a.gif");
        let file = File::create(&gif).unwrap();
        let mut enc = image::codecs::gif::GifEncoder::new(file);
        for _ in 0..2 {
            enc.encode_frame(image::Frame::new(image::RgbaImage::new(4, 4)))
                .unwrap();
        }
        drop(enc);
        let out = dir.path().join("out.webp");
        assert!(matches!(
            convert(&gif, &out, Target::Gif),
            Err(Error::Already(_))
        ));
        assert!(matches!(
            convert(&gif, &out, Target::Webp),
            Err(Error::Reason(crate::text::Reason::Animation))
        ));
        let input = dir.path().join("p.png");
        image::RgbImage::new(4, 4).save(&input).unwrap();
        assert!(matches!(
            convert(&input, &out, Target::Png),
            Err(Error::Already(_))
        ));
    }
}
