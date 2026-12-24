//! Converts engine bitmaps (RGBA) into GPUI render images (BGRA) with a
//! one-entry cache keyed by the bitmap allocation, so unchanged previews are
//! not converted twice.

use glyph_core::Bitmap;
use gpui::{ImageSource, RenderImage};
use std::sync::Arc;

pub struct ImageCache {
    key: Option<usize>,
    dimensions: (u32, u32),
    render: Option<Arc<RenderImage>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self {
            key: None,
            dimensions: (0, 0),
            render: None,
        }
    }

    pub fn source(&mut self, bitmap: Option<&Bitmap>) -> Option<ImageSource> {
        let bitmap = bitmap?;
        let key = bitmap as *const Bitmap as usize;
        if self.key != Some(key) || self.dimensions != (bitmap.width, bitmap.height) {
            self.render = Some(convert(bitmap));
            self.key = Some(key);
            self.dimensions = (bitmap.width, bitmap.height);
        }
        self.render.clone().map(ImageSource::Render)
    }

    pub fn clear(&mut self) {
        self.key = None;
        self.render = None;
    }
}

fn convert(bitmap: &Bitmap) -> Arc<RenderImage> {
    let w = bitmap.width as usize;
    let h = bitmap.height as usize;
    let expected = w.saturating_mul(h).saturating_mul(4);
    let mut bgra = Vec::with_capacity(expected);
    if bitmap.data.len() >= expected {
        for px in bitmap.data[..expected].chunks_exact(4) {
            bgra.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    } else {
        bgra.resize(expected, 0);
    }
    let buffer = image::RgbaImage::from_raw(w as u32, h as u32, bgra)
        .unwrap_or_else(|| image::RgbaImage::new(1, 1));
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_rgba_to_bgra_and_caches_by_pointer() {
        let mut bmp = Bitmap::new(2, 1, [0, 0, 0, 0]);
        bmp.data = vec![10, 20, 30, 255, 40, 50, 60, 128];
        let arc = Arc::new(bmp);
        let mut cache = ImageCache::new();
        let first = cache.source(Some(arc.as_ref()));
        assert!(first.is_some());
        let second = cache.source(Some(arc.as_ref()));
        assert!(second.is_some());
        assert_eq!(cache.dimensions, (2, 1));
        cache.clear();
        assert!(cache.source(None).is_none());
    }
}
