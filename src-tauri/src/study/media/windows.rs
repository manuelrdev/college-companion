use super::{Extraction, NativeChunk};
use crate::error::{AppError, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use windows::{
    core::HSTRING,
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::{
        StorageFile,
        Streams::{DataReader, InMemoryRandomAccessStream},
    },
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
fn failed() -> AppError {
    AppError::new("media_failed", "Windows could not read this PDF. Use an unlocked PDF, or attach its text transcript. The original is preserved.")
}
fn empty() -> Extraction {
    Extraction {
        chunks: vec![],
        warnings: vec![],
        error: None,
        preview_png: None,
        page_count: None,
        cloud: None,
    }
}
fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(AppError::new("canceled", "Extraction canceled."))
    } else {
        Ok(())
    }
}
pub(super) fn extract(
    path: &Path,
    mode: &str,
    page: i32,
    cancel: &AtomicBool,
) -> Result<Extraction> {
    check_cancel(cancel)?;
    let mut result = empty();
    if mode == "cloud" {
        use std::os::windows::fs::MetadataExt;
        result.cloud = Some(crate::library::write::cloud_placeholder_attributes(
            std::fs::metadata(path)?.file_attributes(),
        ));
        return Ok(result);
    }
    if !["pdf", "preview"].contains(&mode) {
        // Windows OCR requires MSIX package identity. This NSIS release never
        // substitutes separately billed cloud OCR or transcription.
        return Err(AppError::new("transcript_required", "On Windows, attach a UTF-8 transcript or use Edit transcript for images, scans, audio, and video. Automatic OCR and speech extraction are currently available on macOS. The original attachment is preserved."));
    }
    if std::fs::metadata(path)?.len() > 64 * 1024 * 1024 {
        return Err(AppError::new(
            "material_limit",
            "Split this PDF into files smaller than 64 MB for Windows extraction.",
        ));
    }
    if mode == "preview" {
        return preview(path, page);
    }
    let pages = pdf_extract::extract_text_by_pages(path).map_err(|_| failed())?;
    if pages.len() > 1000 || pages.iter().map(String::len).sum::<usize>() > 16 * 1024 * 1024 {
        return Err(AppError::new(
            "material_limit",
            "Split this PDF into smaller chapters.",
        ));
    }
    result.page_count = Some(pages.len() as u32);
    for (i, text) in pages.into_iter().enumerate() {
        check_cancel(cancel)?;
        if !text.trim().is_empty() {
            result.chunks.push(NativeChunk {
                text,
                page: Some(i as u32 + 1),
                start_seconds: None,
                end_seconds: None,
            });
        }
    }
    if result.chunks.is_empty() {
        return Err(AppError::new("transcript_required", "This PDF has no selectable text. On Windows, add its text transcript or import a searchable PDF. No cloud OCR was used."));
    }
    Ok(result)
}
fn preview(path: &Path, index: i32) -> Result<Extraction> {
    // Background extraction threads initialize their own WinRT apartment.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| failed())?;
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }
    let _apartment = Apartment;
    let operation = || -> windows::core::Result<Extraction> {
        let path = HSTRING::from(dunce::simplified(path).as_os_str());
        let file = StorageFile::GetFileFromPathAsync(&path)?.join()?;
        let pdf = PdfDocument::LoadFromFileAsync(&file)?.join()?;
        let count = pdf.PageCount()?;
        if count == 0 || index < 0 || index as u32 >= count {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80070057u32 as i32,
            )));
        }
        let page = pdf.GetPage(index as u32)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth(1200)?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)?
            .join()?;
        let size = stream.Size()?;
        if size > 16 * 1024 * 1024 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x8007000eu32 as i32,
            )));
        }
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        if reader.LoadAsync(size as u32)?.join()? != size as u32 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004005u32 as i32,
            )));
        }
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        page.Close()?;
        let mut result = empty();
        result.preview_png = Some(STANDARD.encode(bytes));
        result.page_count = Some(count);
        Ok(result)
    };
    operation().map_err(|_| failed())
}
