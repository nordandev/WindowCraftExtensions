// Made by Nordan
use crate::{Error, Result, text::Reason};
use image::{DynamicImage, GenericImageView, RgbaImage, imageops};
use vtracer::{ColorImage, Config, FitMode};

pub const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 1536;

pub fn trace(picture: DynamicImage) -> Result<String> {
    let (width, height) = picture.dimensions();
    // Bound the clustering work while keeping the original canvas size.
    let mut pixels = if width.max(height) > MAX_SIDE {
        picture
            .resize(MAX_SIDE, MAX_SIDE, imageops::FilterType::Triangle)
            .into_rgba8()
    } else {
        picture.into_rgba8()
    };
    let (w, h) = pixels.dimensions();
    let alpha = pixels.pixels().map(|pixel| pixel[3]).max().unwrap_or(0);
    if alpha == 0 {
        return Ok(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"/>"#
        ));
    }
    // The tracer detects transparency by sampling a few rows. A clear
    // border makes it detect even a small hole in an otherwise opaque logo.
    for pixel in pixels.pixels_mut() {
        pixel[3] = if pixel[3] < alpha.div_ceil(2) { 0 } else { 255 };
    }
    let mut padded = RgbaImage::new(w + 2, h + 2);
    imageops::replace(&mut padded, &pixels, 1, 1);
    drop(pixels);
    let image = ColorImage {
        width: padded.width() as usize,
        height: padded.height() as usize,
        pixels: padded.into_raw(),
    };
    let mut config = Config::default();
    if w.min(h) <= 64 {
        config.filter_speckle = 0;
        config.mode = FitMode::Pixel;
    }
    let invalid = |e: vtracer::Error| Error::Invalid(e.to_string());
    let pipeline = config.build().map_err(invalid)?;
    let mut doc = pipeline.run(&image).map_err(invalid)?;
    if doc.shapes.is_empty() {
        return Err(Error::Reason(Reason::InvalidInput));
    }
    doc.width = width;
    doc.height = height;
    let mut svg = pipeline.writer.write(&doc);
    let root = svg.find("<svg ").ok_or(Error::Reason(Reason::InvalidInput))?;
    // Keep uniform opacity even when the entire illustration is translucent.
    let opacity = f32::from(alpha) / 255.0;
    svg.insert_str(
        root + 5,
        &format!(r#"viewBox="1 1 {w} {h}" opacity="{opacity}" "#),
    );
    if svg.len() as u64 > MAX_BYTES {
        return Err(Error::Reason(Reason::TooLarge));
    }
    Ok(svg)
}
