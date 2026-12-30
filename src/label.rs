//! The words on the wallpaper: the title of the painting, its painter and its year. They are a part of the picture that is
//! hung, so nothing of Umber has to run to show them.
use crate::{catalog::Painting, picture::Picture, settings::Settings};
use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId,
    epaint::text::{FontTweak, Fonts, LayoutJob, TextFormat, TextOptions, VariationCoords},
};

/// The part of a screen that no taskbar or dock covers, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Free {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Free {
    pub const ALL: Free = Free { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
}

/// The words with their shadow, and where they go.
pub struct Words {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// For each pixel, how much of the picture stays and how much white comes on it, both 0 to 255.
    pub pixels: Vec<(u8, u8)>,
}

/// The font of the person's choice first, then those that have the letters it lacks.
fn fonts(kind: &str) -> FontDefinitions {
    let mut f = FontDefinitions::empty();
    let weight = if kind == "bold" { 600.0 } else { 400.0 };
    let mut names = Vec::new();
    for (i, data) in crate::fonts::label(kind).into_iter().enumerate() {
        let mut data = FontData::from_owned(data);
        data.tweak = FontTweak { coords: VariationCoords::new([(b"wght", weight)]), ..Default::default() };
        f.font_data.insert(i.to_string(), data.into());
        names.push(i.to_string());
    }
    f.families.insert(FontFamily::Proportional, names);
    f
}

/// Sets the words for a picture of this size. `zoom` makes them larger than they would be, for the small wall in the window.
pub fn set(p: &Painting, s: &Settings, width: u32, height: u32, free: Free, zoom: f32) -> Option<Words> {
    let definitions = fonts(&s.label_font);
    if definitions.font_data.is_empty() {
        return None;
    }
    let factor = match s.label_size.as_str() {
        "small" => 0.75,
        "large" => 1.4,
        _ => 1.0,
    };
    let size = (height as f32 * 0.02 * factor * zoom).max(6.0);
    let mut fonts = Fonts::new(TextOptions { max_texture_side: 4096, font_hinting: false, ..Default::default() }, definitions);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width as f32 * (0.4 * zoom).min(0.85);
    job.append(&p.title, 0.0, TextFormat::simple(FontId::proportional(size), Color32::WHITE));
    job.append(&format!("\n{}", p.by()), 0.0, TextFormat::simple(FontId::proportional(size * 0.72), Color32::WHITE));
    let galley = fonts.layout_uncached(1.0, job.into());
    let atlas = fonts.image();

    let (across, down) = s.label_place.split_once('-').map_or(("left", "bottom"), |(d, a)| (a, d));
    // Each row stands at the side where the words are.
    let mut glyphs = Vec::new();
    let mut widest = 0i32;
    let rows: Vec<_> = galley
        .rows
        .iter()
        .map(|row| {
            let all: Vec<_> = row
                .row
                .glyphs
                .iter()
                .filter(|g| !g.uv_rect.is_nothing())
                .map(|g| {
                    let at = row.pos + g.pos.to_vec2() + g.uv_rect.offset;
                    (at.x.round() as i32, at.y.round() as i32, g.uv_rect)
                })
                .collect();
            let left = all.iter().map(|g| g.0).min().unwrap_or(0);
            let right = all.iter().map(|g| g.0 + (g.2.max[0] - g.2.min[0]) as i32).max().unwrap_or(0);
            widest = widest.max(right - left);
            (all, left, right - left)
        })
        .collect();
    for (all, left, wide) in rows {
        let push = match across {
            "right" => widest - wide,
            "middle" => (widest - wide) / 2,
            _ => 0,
        };
        glyphs.extend(all.into_iter().map(|(x, y, uv)| (x - left + push, y, uv)));
    }
    let top = glyphs.iter().map(|g| g.1).min()?;
    let bottom = glyphs.iter().map(|g| g.1 + (g.2.max[1] - g.2.min[1]) as i32).max()?;

    // Room for the shadow on every side.
    let soft = (size * 0.35).ceil() as i32;
    let (w, h) = ((widest + soft * 4) as usize, (bottom - top + soft * 4) as usize);
    let mut ink = vec![0u8; w * h];
    for (x, y, uv) in glyphs {
        for (dy, v) in (uv.min[1]..uv.max[1]).enumerate() {
            for (dx, u) in (uv.min[0]..uv.max[0]).enumerate() {
                let (px, py) = (x + soft * 2 + dx as i32, y - top + soft * 2 + dy as i32);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let a = atlas.pixels()[v as usize * atlas.resolution()[0] + u as usize].a();
                    let to = &mut ink[py as usize * w + px as usize];
                    *to = (*to).max(a);
                }
            }
        }
    }
    let shade = blur(&blur(&ink, w, h, soft as usize), w, h, soft as usize);
    let strong = 1.0 - s.label_dim_percent() as f32 / 100.0;
    let pixels = ink
        .iter()
        .zip(&shade)
        .map(|(ink, shade)| {
            let dark = (*shade as f32 / 255.0 * 1.6).min(0.7) * strong;
            let white = *ink as f32 / 255.0 * strong;
            (((1.0 - dark) * (1.0 - white) * 255.0).round() as u8, (white * 255.0).round() as u8)
        })
        .collect();

    // The words themselves keep this far from the edge. The shadow may go into that.
    let edge = height as f32 * 0.03 * zoom.sqrt();
    let (ww, hh) = (width as f32, height as f32);
    let half = soft as f32 * 2.0;
    let x = match across {
        "right" => free.right * ww - edge - widest as f32 - half,
        "middle" => (free.left + free.right) / 2.0 * ww - w as f32 / 2.0,
        _ => free.left * ww + edge - half,
    };
    let y = if down == "top" { free.top * hh + edge - half } else { free.bottom * hh - edge - (bottom - top) as f32 - half };
    Some(Words { x: x.max(0.0) as u32, y: y.max(0.0) as u32, width: w as u32, height: h as u32, pixels })
}

/// The average of the pixels around each one, first along the rows and then along the columns.
fn blur(from: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let line = |get: &dyn Fn(usize) -> u8, n: usize, put: &mut dyn FnMut(usize, u8)| {
        let mut sum: u32 = (0..r.min(n)).map(|i| get(i) as u32).sum();
        for i in 0..n {
            if i + r < n {
                sum += get(i + r) as u32;
            }
            if i > r {
                sum -= get(i - r - 1) as u32;
            }
            put(i, (sum / (2 * r as u32 + 1)) as u8);
        }
    };
    let mut half = vec![0u8; w * h];
    for y in 0..h {
        line(&|x| from[y * w + x], w, &mut |x, v| half[y * w + x] = v);
    }
    let mut out = vec![0u8; w * h];
    for x in 0..w {
        line(&|y| half[y * w + x], h, &mut |y, v| out[y * w + x] = v);
    }
    out
}

impl Words {
    pub fn draw(&self, to: &mut Picture) {
        for y in 0..self.height.min(to.height.saturating_sub(self.y)) {
            for x in 0..self.width.min(to.width.saturating_sub(self.x)) {
                let (stays, white) = self.pixels[(y * self.width + x) as usize];
                let at = ((self.y + y) * to.width + self.x + x) as usize * 4;
                for c in &mut to.pixels[at..at + 3] {
                    *c = ((*c as u32 * stays as u32 + 127) / 255 + white as u32).min(255) as u8;
                }
            }
        }
    }

    /// For the window, which lays it over a picture itself.
    pub fn image(&self) -> egui::ColorImage {
        let pixels = self.pixels.iter().map(|(stays, white)| Color32::from_rgba_premultiplied(*white, *white, *white, 255 - stays)).collect();
        egui::ColorImage::new([self.width as usize, self.height as usize], pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, settings};

    fn gray() -> Picture {
        Picture { width: 1280, height: 720, pixels: [100, 100, 100, 255].repeat(1280 * 720) }
    }

    /// The middle of all pixels that got lighter.
    fn middle(p: &Picture) -> Option<(usize, usize)> {
        let lit: Vec<usize> = p.pixels.chunks(4).enumerate().filter(|(_, c)| c[0] > 140).map(|(i, _)| i).collect();
        (!lit.is_empty()).then(|| (lit.iter().map(|i| i % 1280).sum::<usize>() / lit.len(), lit.iter().map(|i| i / 1280).sum::<usize>() / lit.len()))
    }

    #[test]
    fn the_words_are_where_they_should_be() {
        for (place, _) in settings::LABEL_PLACE {
            let s = Settings { label_place: place.to_string(), ..Default::default() };
            let free = Free { bottom: 0.95, ..Free::ALL };
            let mut p = gray();
            set(&catalog::all()[0], &s, 1280, 720, free, 1.0).unwrap().draw(&mut p);
            let (x, y) = middle(&p).expect("there are words");
            assert_eq!(y < 360, place.starts_with("top"), "{place}");
            assert_eq!(x < 480, place.ends_with("left"), "{place}");
            assert_eq!(x > 800, place.ends_with("right"), "{place}");
            assert!(p.pixels.chunks(4).skip(1280 * 684).all(|c| c[0] <= 100), "{place}: nothing white under the taskbar");
        }
    }

    #[test]
    fn dimmer_words_are_darker() {
        let light = |dim: &str| {
            let s = Settings { label_dim: dim.into(), ..Default::default() };
            let mut p = gray();
            set(&catalog::all()[0], &s, 1280, 720, Free::ALL, 1.0).unwrap().draw(&mut p);
            p.pixels.chunks(4).map(|c| c[0]).max().unwrap()
        };
        assert!(light("0") > 230 && light("60") < light("30") && light("30") < light("0"));
    }

    #[test]
    fn every_font_and_every_painting_fits() {
        for (font, _) in settings::LABEL_FONT {
            let s = Settings { label_font: font.to_string(), label_size: "large".into(), ..Default::default() };
            let longest = catalog::all().iter().max_by_key(|p| p.title.len()).unwrap();
            let w = set(longest, &s, 1280, 720, Free::ALL, 1.0).unwrap();
            assert!(w.x + w.width < 1280 && w.y + w.height <= 720 + 40, "{font}");
        }
    }
}
