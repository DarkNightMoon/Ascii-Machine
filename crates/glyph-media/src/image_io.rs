//! Still-image import/export with two-stage limit checks and the PNG recipe
//! chunk used by reference exports.

use crate::limits;
use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use std::io::Cursor;

pub const RECIPE_CHUNK_KEY: &str = "glyph-recipe";

#[derive(Clone, Debug)]
pub struct DecodedImage {
    pub bitmap: Bitmap,
    pub format: String,
    pub recipe: Option<String>,
}

/// Decode PNG bytes into a bitmap.
pub fn decode_png(bytes: &[u8]) -> GlyphResult<Bitmap> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|e| {
        GlyphError::new(
            codes::MEDIA_DECODE_FAILED,
            format!("PNG decode failed: {e}"),
        )
    })?;
    let rgba = img.to_rgba8();
    check_pixels(rgba.width() as u64 * rgba.height() as u64)?;
    Ok(Bitmap::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}

/// Read the recipe carried in a PNG `tEXt` chunk, if any.
pub fn png_recipe(bytes: &[u8]) -> Option<String> {
    let dec = png::Decoder::new(Cursor::new(bytes));
    let reader = dec.read_info().ok()?;
    reader
        .info()
        .uncompressed_latin1_text
        .iter()
        .find(|t| t.keyword == RECIPE_CHUNK_KEY)
        .map(|t| t.text.clone())
}

/// Encode a bitmap as PNG (RGBA), optionally embedding a recipe payload.
pub fn encode_png(bmp: &Bitmap, recipe: Option<&str>) -> GlyphResult<Vec<u8>> {
    if bmp.width > limits::MAX_STILL_DIM || bmp.height > limits::MAX_STILL_DIM {
        return Err(GlyphError::new(
            codes::EXPORT_SOURCE_TOO_LARGE,
            format!(
                "still images are capped at {}px (got {}x{})",
                limits::MAX_STILL_DIM,
                bmp.width,
                bmp.height
            ),
        ));
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, bmp.width, bmp.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Some(r) = recipe {
            enc.add_text_chunk(RECIPE_CHUNK_KEY.to_string(), r.to_string())
                .map_err(|e| {
                    GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("PNG text chunk: {e}"))
                })?;
        }
        let mut writer = enc.write_header().map_err(|e| {
            GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("PNG header: {e}"))
        })?;
        writer
            .write_image_data(&bmp.data)
            .map_err(|e| GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("PNG data: {e}")))?;
    }
    Ok(out)
}

fn check_pixels(px: u64) -> GlyphResult<()> {
    if px > limits::MAX_IMAGE_PIXELS {
        return Err(GlyphError::new(
            codes::MEDIA_IMAGE_TOO_LARGE,
            format!(
                "image is {px} pixels; the limit is {} pixels",
                limits::MAX_IMAGE_PIXELS
            ),
        ));
    }
    Ok(())
}

/// Decode any supported image, applying the documented limits: the 200 MB
/// hard ceiling is checked before decoding; 25 megapixels and 40 MB after.
pub fn decode_image(bytes: &[u8]) -> GlyphResult<DecodedImage> {
    if bytes.len() as u64 > limits::HARD_CEILING {
        return Err(GlyphError::new(
            codes::MEDIA_HARD_CEILING,
            format!(
                "file is {:.1} MB; anything over {} MB is refused without decoding",
                bytes.len() as f64 / 1048576.0,
                limits::HARD_CEILING / 1048576
            ),
        ));
    }
    let format = image::guess_format(bytes).map_err(|_| {
        GlyphError::new(codes::MEDIA_UNSUPPORTED_FORMAT, "unrecognised image format")
    })?;
    let fmt_name = match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::WebP => "webp",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::Bmp => "bmp",
        image::ImageFormat::Tiff => "tiff",
        _ => "other",
    };
    // Reject huge dimensions from the header before allocating.
    if let Ok(reader) = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format() {
        if let Ok((w, h)) = reader.into_dimensions() {
            check_pixels(w as u64 * h as u64)?;
        }
    }
    let img = image::load_from_memory_with_format(bytes, format)
        .map_err(|e| GlyphError::new(codes::MEDIA_DECODE_FAILED, format!("decode failed: {e}")))?;
    let rgba = img.to_rgba8();
    check_pixels(rgba.width() as u64 * rgba.height() as u64)?;
    if bytes.len() > limits::MAX_IMAGE_BYTES {
        return Err(GlyphError::new(
            codes::MEDIA_IMAGE_TOO_LARGE,
            format!(
                "image is {:.1} MB; the limit is {} MB",
                bytes.len() as f64 / 1048576.0,
                limits::MAX_IMAGE_BYTES / 1048576
            ),
        ));
    }
    let recipe = if format == image::ImageFormat::Png {
        png_recipe(bytes)
    } else {
        None
    };
    Ok(DecodedImage {
        bitmap: Bitmap::from_rgba(rgba.width(), rgba.height(), rgba.into_raw()),
        format: fmt_name.to_string(),
        recipe,
    })
}

pub fn decode_image_file(path: &std::path::Path) -> GlyphResult<DecodedImage> {
    let meta = std::fs::metadata(path)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
    if meta.len() > limits::HARD_CEILING {
        return Err(GlyphError::new(
            codes::MEDIA_HARD_CEILING,
            format!(
                "{} is {:.1} MB; the hard ceiling is {} MB",
                path.display(),
                meta.len() as f64 / 1048576.0,
                limits::HARD_CEILING / 1048576
            ),
        ));
    }
    let bytes = std::fs::read(path)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
    decode_image(&bytes)
}

/// Encode a still in one of the non-animated formats (PNG, JPEG, WebP, BMP, TIFF).
pub fn encode_still(bmp: &Bitmap, format: &str, quality: u8) -> GlyphResult<Vec<u8>> {
    if bmp.width > limits::MAX_STILL_DIM || bmp.height > limits::MAX_STILL_DIM {
        return Err(GlyphError::new(
            codes::EXPORT_SOURCE_TOO_LARGE,
            format!("still images are capped at {}px", limits::MAX_STILL_DIM),
        ));
    }
    let fmt = format.to_ascii_lowercase();
    if fmt == "png" {
        return encode_png(bmp, None);
    }
    let img =
        image::RgbaImage::from_raw(bmp.width, bmp.height, bmp.data.clone()).ok_or_else(|| {
            GlyphError::new(codes::EXPORT_ENCODE_FAILED, "bitmap buffer size mismatch")
        })?;
    let mut out = Vec::new();
    let q = quality.clamp(1, 100);
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let res = match fmt.as_str() {
        "jpeg" | "jpg" => {
            // JPEG has no alpha: flatten onto white.
            let mut rgb = image::RgbImage::new(bmp.width, bmp.height);
            for (x, y, p) in dyn_img.to_rgba8().enumerate_pixels() {
                let a = p[3] as f32 / 255.0;
                rgb.put_pixel(
                    x,
                    y,
                    image::Rgb([
                        (p[0] as f32 * a + 255.0 * (1.0 - a)) as u8,
                        (p[1] as f32 * a + 255.0 * (1.0 - a)) as u8,
                        (p[2] as f32 * a + 255.0 * (1.0 - a)) as u8,
                    ]),
                );
            }
            let mut w = Cursor::new(&mut out);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, q).encode_image(&rgb)
        }
        "webp" => dyn_img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::WebP),
        "bmp" => dyn_img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Bmp),
        "tiff" | "tif" => dyn_img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Tiff),
        other => {
            return Err(GlyphError::new(
                codes::EXPORT_FORMAT_UNAVAILABLE,
                format!("format '{other}' is not a still image format"),
            ))
        }
    };
    res.map_err(|e| GlyphError::new(codes::EXPORT_ENCODE_FAILED, format!("{fmt}: {e}")))?;
    Ok(out)
}

/// Rich metadata for the info panel.
pub fn image_info(bytes: &[u8]) -> GlyphResult<serde_json::Value> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| GlyphError::new(codes::MEDIA_DECODE_FAILED, e.to_string()))?;
    Ok(serde_json::json!({
        "width": img.width(), "height": img.height(),
        "megapixels": (img.width() as f64 * img.height() as f64 / 1e6 * 100.0).round() / 100.0,
        "color": format!("{:?}", img.color()),
        "bytes": bytes.len(),
    }))
}
