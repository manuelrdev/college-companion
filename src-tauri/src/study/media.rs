#[cfg(not(target_os = "windows"))]
use crate::error::AppError;
use crate::error::Result;
use serde::Deserialize;
#[cfg(target_os = "macos")]
use std::sync::atomic::Ordering;
use std::{path::Path, sync::atomic::AtomicBool};
#[cfg(target_os = "windows")]
#[path = "media/windows.rs"]
mod windows;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeChunk {
    pub text: String,
    pub page: Option<u32>,
    pub start_seconds: Option<f64>,
    pub end_seconds: Option<f64>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extraction {
    #[serde(default)]
    pub chunks: Vec<NativeChunk>,
    #[serde(default)]
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub preview_png: Option<String>,
    pub page_count: Option<u32>,
    pub cloud: Option<bool>,
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn cc_media_extract(
        path: *const std::ffi::c_char,
        mode: *const std::ffi::c_char,
        language: *const std::ffi::c_char,
        page: i32,
        audio: bool,
        cancel: Option<extern "C" fn(*mut std::ffi::c_void) -> bool>,
        context: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_char;
    fn cc_media_free(value: *mut std::ffi::c_char);
}
#[cfg(target_os = "macos")]
extern "C" fn canceled(context: *mut std::ffi::c_void) -> bool {
    if context.is_null() {
        return false;
    }
    // The synchronous FFI call holds the borrowed AtomicBool alive until Swift returns.
    unsafe { (*(context as *const AtomicBool)).load(Ordering::Relaxed) }
}
pub fn extract(
    path: &Path,
    mode: &str,
    language: &str,
    page: i32,
    audio: bool,
    cancel: &AtomicBool,
) -> Result<Extraction> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{CStr, CString};
        let path = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| AppError::new("unsafe_path", "The source path is invalid."))?;
        let mode = CString::new(mode)
            .map_err(|_| AppError::new("invalid_media", "The material type is invalid."))?;
        let language = CString::new(language).map_err(|_| {
            AppError::new(
                "invalid_language",
                "Choose a supported transcription language.",
            )
        })?;
        let pointer = unsafe {
            cc_media_extract(
                path.as_ptr(),
                mode.as_ptr(),
                language.as_ptr(),
                page,
                audio,
                Some(canceled),
                cancel as *const AtomicBool as *mut std::ffi::c_void,
            )
        };
        if pointer.is_null() {
            return Err(AppError::new(
                "media_failed",
                "The native extractor could not return a result.",
            ));
        }
        let bytes = unsafe { CStr::from_ptr(pointer).to_bytes().to_vec() };
        unsafe { cc_media_free(pointer) };
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(AppError::new(
                "material_limit",
                "This extracted material is too large. Split it into chapters.",
            ));
        }
        let value: Extraction = serde_json::from_slice(&bytes)?;
        if let Some(error) = &value.error {
            return Err(AppError::new(
                if cancel.load(Ordering::Relaxed) {
                    "canceled"
                } else {
                    "media_failed"
                },
                error,
            ));
        }
        Ok(value)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (language, audio);
        windows::extract(path, mode, page, cancel)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (path, mode, language, page, audio, cancel);
        Err(AppError::new("unsupported_platform","Native media extraction is available in the macOS release. Import a text transcript on this platform."))
    }
}
