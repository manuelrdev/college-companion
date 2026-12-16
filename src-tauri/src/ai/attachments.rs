//! Images pasted or picked into the chat composer. They are distinct from class
//! materials: they stay with the conversation under `sessions/attachments/`,
//! sync with the class folder, and are only ever sent to the Vision tier.
use super::{provider::ImagePart, types::ImageAttachment};
use crate::{
    error::{AppError, Result},
    storage::safe_join,
};
use base64::Engine;
use std::{fs, io::Write, path::Path};
use uuid::Uuid;

pub const MAX_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_PER_MESSAGE: usize = 4;

/// Recognizes the image from its leading bytes; the declared type is never trusted.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}
pub fn extension(mime: &str) -> Result<&'static str> {
    Ok(match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return Err(unsupported()),
    })
}
fn unsupported() -> AppError {
    AppError::new(
        "image_unsupported",
        "Use a PNG, JPEG, GIF, or WebP image of at most 5 MB.",
    )
}
fn relative(attachment: &ImageAttachment) -> Result<String> {
    Ok(format!(
        "sessions/attachments/{}.{}",
        attachment.id,
        extension(&attachment.mime_type)?
    ))
}
pub fn decode(data: &str) -> Result<Vec<u8>> {
    let data = data
        .split_once(',')
        .filter(|(head, _)| head.starts_with("data:"))
        .map_or(data, |(_, body)| body);
    if data.len() > MAX_BYTES / 3 * 4 + 8 {
        return Err(unsupported());
    }
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|_| unsupported())
}
pub fn save(root: &Path, device: Uuid, bytes: &[u8]) -> Result<ImageAttachment> {
    crate::library::ensure_writable_class(root)?;
    if bytes.len() < 16 || bytes.len() > MAX_BYTES {
        return Err(unsupported());
    }
    let mime = sniff(bytes).ok_or_else(unsupported)?;
    let attachment = ImageAttachment {
        id: Uuid::new_v4(),
        mime_type: mime.into(),
        size: bytes.len() as u64,
    };
    let path = safe_join(root, &relative(&attachment)?)?;
    let folder = path.parent().unwrap().to_path_buf();
    crate::library::write::coordinated(root, device, || {
        fs::create_dir_all(&folder)?;
        let mut staging = tempfile::Builder::new()
            .prefix(".cc-write-")
            .tempfile_in(&folder)?;
        staging.write_all(bytes)?;
        staging.as_file().sync_all()?;
        staging.persist_noclobber(&path).map_err(|e| e.error)?;
        Ok(())
    })?;
    Ok(attachment)
}
/// Reads an attachment back, re-checking its size and type on disk.
pub fn read(root: &Path, attachment: &ImageAttachment) -> Result<Vec<u8>> {
    let path = safe_join(root, &relative(attachment)?)?;
    let bytes = fs::read(path).map_err(|_| {
        AppError::new(
            "image_missing",
            "An image in this conversation is missing. It may still be syncing.",
        )
    })?;
    if bytes.len() > MAX_BYTES || sniff(&bytes) != Some(attachment.mime_type.as_str()) {
        return Err(unsupported());
    }
    Ok(bytes)
}
pub fn find(root: &Path, id: Uuid) -> Result<ImageAttachment> {
    for mime in ["image/png", "image/jpeg", "image/gif", "image/webp"] {
        let candidate = ImageAttachment {
            id,
            mime_type: mime.into(),
            size: 0,
        };
        let path = safe_join(root, &relative(&candidate)?)?;
        if let Ok(meta) = fs::metadata(&path) {
            let attachment = ImageAttachment {
                size: meta.len(),
                ..candidate
            };
            read(root, &attachment)?;
            return Ok(attachment);
        }
    }
    Err(AppError::new(
        "image_missing",
        "This image is no longer attached. Add it again.",
    ))
}
pub fn data_url(root: &Path, attachment: &ImageAttachment) -> Result<String> {
    let bytes = read(root, attachment)?;
    Ok(format!(
        "data:{};base64,{}",
        attachment.mime_type,
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
pub fn part(root: &Path, attachment: &ImageAttachment) -> Result<ImagePart> {
    let bytes = read(root, attachment)?;
    Ok(ImagePart {
        mime: sniff(&bytes).ok_or_else(unsupported)?,
        base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn png() -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0; 32]);
        bytes
    }
    #[test]
    fn validates_images_by_content_and_size() {
        assert_eq!(sniff(&png()), Some("image/png"));
        assert_eq!(sniff(b"%PDF-1.7 not an image"), None);
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("class.json"), "{}").unwrap();
        assert!(save(root.path(), Uuid::nil(), b"GIF89a").is_err());
        assert!(save(root.path(), Uuid::nil(), &vec![0xFF; MAX_BYTES + 1]).is_err());
        let saved = save(root.path(), Uuid::nil(), &png()).unwrap();
        assert_eq!(saved.mime_type, "image/png");
        assert_eq!(
            find(root.path(), saved.id).unwrap().size,
            png().len() as u64
        );
        assert!(data_url(root.path(), &saved)
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(find(root.path(), Uuid::new_v4()).is_err());
        let encoded = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png())
        );
        assert_eq!(decode(&encoded).unwrap(), png());
    }
}
