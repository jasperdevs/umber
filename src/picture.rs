//! Reading, cutting, dimming and mixing pictures. Pixels are 4 bytes: blue, green, red, 255, as screens want them.
use fast_image_resize as fr;
use std::path::Path;

#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Which bytes come first.
#[derive(Clone, Copy, PartialEq)]
pub enum Bytes {
    Bgra,
    Rgba,
}

pub fn decode(jpeg: &[u8], order: Bytes) -> Result<Picture, String> {
    use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let space = if order == Bytes::Bgra { ColorSpace::BGRA } else { ColorSpace::RGBA };
    let options = DecoderOptions::default().jpeg_set_out_colorspace(space);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(jpeg), options);
    let pixels = d.decode().map_err(|e| format!("The picture can't be read: {e}"))?;
    let (w, h) = d.dimensions().ok_or("The picture has no size.")?;
    Ok(Picture { width: w as u32, height: h as u32, pixels })
}

pub fn open(path: &Path, order: Bytes) -> Result<Picture, String> {
    decode(&std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?, order)
}

impl Picture {
    /// Fills the size completely. What doesn't fit is cut off the same on both sides.
    pub fn fill(&self, width: u32, height: u32) -> Result<Picture, String> {
        if (self.width, self.height) == (width, height) {
            return Ok(self.clone());
        }
        let say = |e: &dyn std::fmt::Display| format!("The picture can't be resized: {e}");
        let from = fr::images::ImageRef::new(self.width, self.height, &self.pixels, fr::PixelType::U8x4).map_err(|e| say(&e))?;
        let mut to = fr::images::Image::new(width, height, fr::PixelType::U8x4);
        let how = fr::ResizeOptions::new()
            .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom))
            .fit_into_destination(Some((0.5, 0.5)))
            .use_alpha(false);
        fr::Resizer::new().resize(&from, &mut to, &how).map_err(|e| say(&e))?;
        Ok(Picture { width, height, pixels: to.into_vec() })
    }

    /// Takes light away. The bit that is lost by rounding becomes grain, so that a dark sky has no steps in it.
    pub fn dim(&mut self, percent: u32) {
        let keep = 256 * (100 - percent.min(100)) / 100;
        for p in self.pixels.chunks_exact_mut(4) {
            let grain = fastrand::u8(..) as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * keep + grain) >> 8) as u8;
            }
        }
    }

    pub fn to_jpeg(&self, order: Bytes) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut out, 95);
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        let kind = if order == Bytes::Bgra { jpeg_encoder::ColorType::Bgra } else { jpeg_encoder::ColorType::Rgba };
        e.encode(&self.pixels, self.width as u16, self.height as u16, kind).map_err(|e| format!("The picture can't be written: {e}"))?;
        Ok(out)
    }
}

/// Starts and ends slowly.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One picture of a transition, for systems where Umber paints the desktop itself. `t` goes from 0 to 1.
pub fn between(old: &Picture, new: &Picture, kind: &str, t: f32, out: &mut [u8]) {
    let (w, h) = (new.width as usize, new.height as usize);
    let t = ease(t);
    let mix = |a: &[u8], b: &[u8], part: u32, out: &mut [u8]| {
        for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
            *o = ((*a as u32 * (256 - part) + *b as u32 * part) >> 8) as u8;
        }
    };
    match kind {
        "black" => {
            let (from, part) = if t < 0.5 { (old, 1.0 - t * 2.0) } else { (new, t * 2.0 - 1.0) };
            let part = (part * 256.0) as u32;
            for (o, a) in out.iter_mut().zip(&from.pixels) {
                *o = ((*a as u32 * part) >> 8) as u8;
            }
        }
        "slide" | "wipe" => {
            let seen = ((w as f32 * t) as usize).min(w);
            for y in 0..h {
                let row = y * w * 4;
                let edge = row + (w - seen) * 4;
                if kind == "slide" {
                    out[row..edge].copy_from_slice(&old.pixels[row..edge]);
                    out[edge..row + w * 4].copy_from_slice(&new.pixels[row..row + seen * 4]);
                } else {
                    let edge = row + seen * 4;
                    out[row..edge].copy_from_slice(&new.pixels[row..edge]);
                    out[edge..row + w * 4].copy_from_slice(&old.pixels[edge..row + w * 4]);
                }
            }
        }
        "circle" => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let r = cx.hypot(cy) * t;
            for y in 0..h {
                let row = y * w * 4;
                let dy = y as f32 + 0.5 - cy;
                let half = (r * r - dy * dy).max(0.0).sqrt();
                let (a, b) = ((cx - half).max(0.0) as usize, ((cx + half) as usize).min(w));
                out[row..row + w * 4].copy_from_slice(&old.pixels[row..row + w * 4]);
                if r > dy.abs() {
                    out[row + a * 4..row + b * 4].copy_from_slice(&new.pixels[row + a * 4..row + b * 4]);
                }
            }
        }
        _ => mix(&old.pixels, &new.pixels, (t * 256.0) as u32, out),
    }
}

/// Everything over 1 MB gets memory of its own on Linux, which goes back as soon as it is free. Only for the start of the app.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn large_memory_apart() {
    unsafe extern "C" {
        fn mallopt(what: i32, value: i32) -> i32;
    }
    const M_MMAP_THRESHOLD: i32 = -3;
    unsafe { mallopt(M_MMAP_THRESHOLD, 1 << 20) };
}

/// A painting takes 33 MB while it is on its way to the wall. This asks the system to take that back afterwards, because Linux and macOS
/// would keep it for later. Windows does it by itself.
pub fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(keep: usize) -> i32;
        }
        unsafe { malloc_trim(0) };
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(w: u32, h: u32, c: u8) -> Picture {
        Picture { width: w, height: h, pixels: vec![c; (w * h * 4) as usize] }
    }

    #[test]
    fn every_transition_starts_old_and_ends_new() {
        let (old, new) = (plain(64, 36, 40), plain(64, 36, 200));
        let mut out = vec![0; old.pixels.len()];
        for (kind, _) in crate::settings::TRANSITION {
            between(&old, &new, kind, 0.0, &mut out);
            assert!(out == old.pixels, "{kind} starts with the old one");
            between(&old, &new, kind, 0.5, &mut out);
            assert!(out != old.pixels && out != new.pixels, "{kind} is on its way");
            between(&old, &new, kind, 1.0, &mut out);
            assert!(out == new.pixels, "{kind} ends with the new one");
        }
    }

    #[test]
    fn dimmed_filled_and_written() {
        let mut p = plain(200, 100, 200);
        p.dim(50);
        assert!(p.pixels.chunks(4).all(|c| c[0] == 100));
        let q = decode(&p.fill(96, 54).unwrap().to_jpeg(Bytes::Bgra).unwrap(), Bytes::Bgra).unwrap();
        assert_eq!((q.width, q.height), (96, 54));
        assert!(q.pixels.chunks(4).all(|c| c[0].abs_diff(100) < 3 && c[3] == 255));
    }
}
