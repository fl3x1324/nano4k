//! Saving generated images, thumbnails, PNG metadata, and loading references.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageFormat};

use crate::error::{AppError, AppResult};
use crate::gemini::InputImage;

const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
pub const THUMB_EDGE: u32 = 512;
/// Long-edge cap for reference images; keeps the request under the ~20 MB inline limit.
pub const REF_MAX_EDGE: u32 = 3072;
pub const REF_MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_REQUEST_BYTES: usize = 18 * 1024 * 1024;

pub fn extension_for(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    }
}

fn mime_for_path(p: &Path) -> Option<&'static str> {
    match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Insert an uncompressed iTXt chunk right after IHDR, without re-encoding pixels.
pub fn embed_png_text(png: &[u8], keyword: &str, text: &str) -> AppResult<Vec<u8>> {
    if png.len() < 33 || &png[..8] != PNG_SIG || &png[12..16] != b"IHDR" {
        return Err(AppError::Image("not a PNG".into()));
    }
    let ihdr_end = 8 + 4 + 4 + 13 + 4;
    let mut data = Vec::with_capacity(keyword.len() + text.len() + 5);
    data.extend_from_slice(keyword.as_bytes());
    data.extend_from_slice(&[0, 0, 0]); // null, compression flag, method
    data.push(0); // empty language tag
    data.push(0); // empty translated keyword
    data.extend_from_slice(text.as_bytes());

    let mut chunk = Vec::with_capacity(data.len() + 12);
    chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc = crc32fast::Hasher::new();
    crc.update(b"iTXt");
    crc.update(&data);
    chunk.extend_from_slice(b"iTXt");
    chunk.extend_from_slice(&data);
    chunk.extend_from_slice(&crc.finalize().to_be_bytes());

    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(&png[..ihdr_end]);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&png[ihdr_end..]);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SavedImage {
    pub path: PathBuf,
    pub thumb_path: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// Write the image exactly as returned (no re-encode) plus a JPEG thumbnail
/// in `thumb_dir` (kept out of the user's folder).
pub fn save_generated(
    out_dir: &Path,
    thumb_dir: &Path,
    stem: &str,
    mime: &str,
    bytes: &[u8],
    metadata_json: Option<&str>,
) -> AppResult<SavedImage> {
    std::fs::create_dir_all(out_dir)?;
    let decoded = image::load_from_memory(bytes)?;
    let (width, height) = decoded.dimensions();

    let to_write = match (mime, metadata_json) {
        ("image/png", Some(meta)) => embed_png_text(bytes, "nano4k", meta)?,
        _ => bytes.to_vec(),
    };
    let path = unique_path(out_dir, stem, extension_for(mime));
    std::fs::write(&path, &to_write)?;

    let thumb_path = std::fs::create_dir_all(thumb_dir).ok().and_then(|_| {
        let t = thumb_dir.join(format!(
            "{}.jpg",
            path.file_stem().unwrap_or_default().to_string_lossy()
        ));
        write_thumbnail(&decoded, &t).ok().map(|_| t)
    });

    Ok(SavedImage {
        path,
        thumb_path,
        width,
        height,
        bytes: to_write.len() as u64,
    })
}

fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 1;
    while p.exists() {
        p = dir.join(format!("{stem}-{n}.{ext}"));
        n += 1;
    }
    p
}

fn write_thumbnail(img: &DynamicImage, path: &Path) -> AppResult<()> {
    let t = img
        .resize(THUMB_EDGE, THUMB_EDGE, FilterType::Triangle)
        .to_rgb8();
    t.save_with_format(path, ImageFormat::Jpeg)?;
    Ok(())
}

/// Save a copy of `src` at `dest`. Same format → byte copy (lossless);
/// different extension → re-encode (png/jpg/webp).
pub fn export_image(src: &Path, dest: &Path) -> AppResult<()> {
    let ext = |p: &Path| {
        let e = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if e == "jpeg" {
            "jpg".to_string()
        } else {
            e
        }
    };
    let dest_ext = ext(dest);
    if dest_ext.is_empty() || ext(src) == dest_ext {
        std::fs::copy(src, dest)?;
        return Ok(());
    }
    let img = image::open(src)?;
    match dest_ext.as_str() {
        "jpg" => {
            let mut f = std::io::BufWriter::new(std::fs::File::create(dest)?);
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 95);
            img.to_rgb8().write_with_encoder(enc)?;
        }
        "png" => img.save_with_format(dest, ImageFormat::Png)?,
        "webp" => img.to_rgba8().save_with_format(dest, ImageFormat::WebP)?,
        other => {
            return Err(AppError::InvalidRequest(format!(
                "Can't save as .{other}; use png, jpg or webp."
            )))
        }
    }
    Ok(())
}

/// Decode to RGBA for the clipboard.
pub fn load_rgba(path: &Path) -> AppResult<(Vec<u8>, u32, u32)> {
    let img = image::open(path)?.to_rgba8();
    let (w, h) = img.dimensions();
    Ok((img.into_raw(), w, h))
}

/// Read reference images from disk, downscaling any that are huge.
pub fn load_references(paths: &[String]) -> AppResult<Vec<InputImage>> {
    let mut out = Vec::with_capacity(paths.len());
    let mut total = 0usize;
    for p in paths {
        let path = Path::new(p);
        let mime = mime_for_path(path).ok_or_else(|| {
            AppError::InvalidRequest(format!("Unsupported reference image type: {p}"))
        })?;
        let bytes = std::fs::read(path)
            .map_err(|e| AppError::InvalidRequest(format!("Can't read {p}: {e}")))?;
        let img = prepare_reference(mime, bytes)?;
        total += img.bytes.len() * 4 / 3; // base64 overhead
        out.push(img);
    }
    if total > MAX_REQUEST_BYTES {
        return Err(AppError::InvalidRequest(
            "Reference images are too large in total; use fewer or smaller ones.".into(),
        ));
    }
    Ok(out)
}

pub fn prepare_reference(mime: &str, bytes: Vec<u8>) -> AppResult<InputImage> {
    let img = image::load_from_memory(&bytes)
        .map_err(|e| AppError::InvalidRequest(format!("Not a readable image: {e}")))?;
    let (w, h) = img.dimensions();
    if w.max(h) <= REF_MAX_EDGE && bytes.len() <= REF_MAX_BYTES {
        return Ok(InputImage {
            mime_type: mime.to_string(),
            bytes,
        });
    }
    let img = if w.max(h) > REF_MAX_EDGE {
        img.resize(REF_MAX_EDGE, REF_MAX_EDGE, FilterType::Lanczos3)
    } else {
        img
    };
    let mut buf = Cursor::new(Vec::new());
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 92);
    img.to_rgb8().write_with_encoder(enc)?;
    Ok(InputImage {
        mime_type: "image/jpeg".into(),
        bytes: buf.into_inner(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    pub fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgb<u8>, _> =
            ImageBuffer::from_fn(w, h, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 128]));
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    #[test]
    fn itxt_is_readable_by_png_decoder() {
        let png = png_bytes(4, 3);
        let out = embed_png_text(&png, "nano4k", r#"{"prompt":"café ☕"}"#).unwrap();
        let dec = png::Decoder::new(Cursor::new(out.clone()));
        let reader = dec.read_info().unwrap();
        let info = reader.info();
        assert_eq!(info.utf8_text.len(), 1);
        assert_eq!(info.utf8_text[0].keyword, "nano4k");
        assert_eq!(
            info.utf8_text[0].get_text().unwrap(),
            r#"{"prompt":"café ☕"}"#
        );
        // pixels still decode
        assert_eq!(image::load_from_memory(&out).unwrap().dimensions(), (4, 3));
    }

    #[test]
    fn embed_rejects_non_png() {
        assert!(
            embed_png_text(b"GIF89a.......................................", "k", "v").is_err()
        );
    }

    #[test]
    fn save_writes_file_thumb_and_dims() {
        let dir = tempfile::tempdir().unwrap();
        let png = png_bytes(1200, 600);
        let thumbs = dir.path().join("cache/thumbs");
        let s = save_generated(dir.path(), &thumbs, "img", "image/png", &png, Some("{}")).unwrap();
        assert_eq!((s.width, s.height), (1200, 600));
        assert_eq!(s.path.file_name().unwrap(), "img.png");
        let tp = s.thumb_path.unwrap();
        assert!(tp.starts_with(&thumbs));
        assert_eq!(image::open(tp).unwrap().dimensions(), (512, 256));
        // second save with same stem doesn't overwrite
        let s2 = save_generated(dir.path(), &thumbs, "img", "image/png", &png, None).unwrap();
        assert_eq!(s2.path.file_name().unwrap(), "img-1.png");
    }

    #[test]
    fn save_rejects_garbage() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            save_generated(dir.path(), dir.path(), "x", "image/png", b"nope", None)
                .unwrap_err()
                .kind(),
            "image"
        );
    }

    #[test]
    fn export_copies_or_converts() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.png");
        let png = png_bytes(20, 10);
        std::fs::write(&src, &png).unwrap();
        let same = dir.path().join("copy.png");
        export_image(&src, &same).unwrap();
        assert_eq!(std::fs::read(&same).unwrap(), png);
        let jpg = dir.path().join("b.jpeg");
        export_image(&src, &jpg).unwrap();
        assert_eq!(image::open(&jpg).unwrap().dimensions(), (20, 10));
        let webp = dir.path().join("c.webp");
        export_image(&src, &webp).unwrap();
        assert_eq!(image::open(&webp).unwrap().dimensions(), (20, 10));
        assert!(export_image(&src, &dir.path().join("d.tiff")).is_err());
        let (rgba, w, h) = load_rgba(&src).unwrap();
        assert_eq!((rgba.len(), w, h), (20 * 10 * 4, 20, 10));
    }

    #[test]
    fn small_reference_passes_through_untouched() {
        let png = png_bytes(64, 64);
        let r = prepare_reference("image/png", png.clone()).unwrap();
        assert_eq!(r.bytes, png);
        assert_eq!(r.mime_type, "image/png");
    }

    #[test]
    fn huge_reference_is_downscaled_to_jpeg() {
        let png = png_bytes(4000, 1000);
        let r = prepare_reference("image/png", png).unwrap();
        assert_eq!(r.mime_type, "image/jpeg");
        assert_eq!(
            image::load_from_memory(&r.bytes).unwrap().dimensions(),
            (3072, 768)
        );
    }

    #[test]
    fn load_references_errors() {
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("a.txt");
        std::fs::write(&txt, "x").unwrap();
        assert!(load_references(&[txt.to_string_lossy().into()]).is_err());
        assert!(load_references(&["/definitely/missing.png".into()]).is_err());
        let ok = dir.path().join("ok.png");
        std::fs::write(&ok, png_bytes(8, 8)).unwrap();
        assert_eq!(
            load_references(&[ok.to_string_lossy().into()])
                .unwrap()
                .len(),
            1
        );
    }
}
