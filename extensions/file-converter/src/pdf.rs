// Made by Nordan
use crate::{Error, Result};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
use std::io::Write;

pub fn encode(out: &mut impl Write, rgb: image::RgbImage) -> Result<()> {
    let (width, height) = rgb.dimensions();
    let scale = 0.75_f32.min(14_400.0 / width.max(height) as f32);
    let (w, h) = (width as f32 * scale, height as f32 * scale);
    let pixels = miniz_oxide::deflate::compress_to_vec_zlib(rgb.as_raw(), 6);
    let mut pdf = Pdf::new();
    let (catalog, pages, page, photo, stream) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
    );
    pdf.catalog(catalog).pages(pages);
    pdf.pages(pages).count(1).kids([page]);
    let mut sheet = pdf.page(page);
    sheet
        .parent(pages)
        .media_box(Rect::new(0.0, 0.0, w, h))
        .contents(stream);
    let name = Name(b"Photo");
    sheet.resources().x_objects().pair(name, photo);
    sheet.finish();
    let mut image = pdf.image_xobject(photo, &pixels);
    image
        .width(width as i32)
        .height(height as i32)
        .bits_per_component(8);
    image.color_space().device_rgb();
    image.filter(Filter::FlateDecode);
    image.finish();
    let mut content = Content::new();
    content.transform([w, 0.0, 0.0, h, 0.0, 0.0]).x_object(name);
    pdf.stream(stream, &content.finish());
    out.write_all(&pdf.finish())
        .map_err(|e| Error::io("PDF", e))
}

#[cfg(windows)]
impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Self::Invalid(e.to_string())
    }
}

/// Render every page. Publish a multi-page document as a single new folder
/// only after all pages were written, so a failed run leaves no partial set.
#[cfg(windows)]
pub fn render(
    source: &std::path::Path,
    target: crate::Target,
    progress: &mut dyn FnMut(f32),
) -> Result<std::path::PathBuf> {
    use crate::{image, target, text::Reason};
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: balances the successful call on this thread after the document is dropped.
            unsafe { RoUninitialize() };
        }
    }
    // SAFETY: the converter runs synchronously on the CLI thread.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let _apartment = Apartment;
    let fail = |e| Error::io(crate::file_name(source), e);
    let path = std::path::absolute(source).map_err(fail)?;
    let file = StorageFile::GetFileFromPathAsync(&path.as_os_str().into())?.join()?;
    let document = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let count = document.PageCount()?;
    if count == 0 {
        return Err(Error::Reason(Reason::InvalidInput));
    }
    let parent = path.parent().ok_or(Error::Reason(Reason::InvalidInput))?;
    let temp = (count > 1)
        .then(|| {
            tempfile::Builder::new()
                .prefix(".wc-pages-")
                .tempdir_in(parent)
        })
        .transpose()
        .map_err(fail)?;
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    for index in 0..count {
        let page = document.GetPage(index)?;
        let size = page.Size()?;
        image::check_size(size.Width.ceil() as u32, size.Height.ceil() as u32)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderToStreamAsync(&stream)?.join()?;
        page.Close()?;
        let length = stream.Size()?;
        if length > 256 * 1024 * 1024 {
            return Err(Error::Reason(Reason::TooLarge));
        }
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let read = reader.LoadAsync(length as u32)?.join()?;
        if u64::from(read) != length {
            return Err(Error::Reason(Reason::InvalidInput));
        }
        let mut bytes = vec![0; read as usize];
        reader.ReadBytes(&mut bytes)?;
        let picture =
            ::image::load_from_memory(&bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        let Some(pages) = &temp else {
            let output = target::output_path(source, target);
            let staged = tempfile::NamedTempFile::new_in(parent)
                .map_err(fail)?
                .into_temp_path();
            image::encode(picture, &staged, target)?;
            staged
                .persist_noclobber(&output)
                .map_err(|e| fail(e.error))?;
            progress(1.0);
            return Ok(output);
        };
        let page_name = format!("{:04}.{}", index + 1, target.extension());
        image::encode(picture, &pages.path().join(page_name), target)?;
        progress((index + 1) as f32 / count as f32);
    }
    let mut folder = parent.join(format!("{stem} (PDF)"));
    let mut n = 2;
    while folder.try_exists().map_err(fail)? {
        folder = parent.join(format!("{stem} (PDF {n})"));
        n += 1;
    }
    let pages = temp.ok_or(Error::Reason(Reason::InvalidInput))?;
    std::fs::rename(pages.path(), &folder).map_err(fail)?;
    Ok(folder)
}
