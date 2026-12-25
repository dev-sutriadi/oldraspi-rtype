//! Large monospace text for what is being typed; menus and labels use `ruztpi_ui::draw::Fonts`.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use ruztpi_ui::draw::Canvas;
use std::collections::HashMap;

struct Bitmap {
    left: i32,
    top: i32,
    w: i32,
    data: Vec<u8>,
}

/// DejaVu Sans Mono in any size, mapped from disk like the interface font.
pub struct Mono {
    face: Option<FontRef<'static>>,
    cache: HashMap<(char, u32), Bitmap>,
}

impl Mono {
    pub fn load() -> Self {
        const DIRS: [&str; 3] = ["/usr/share/fonts/dejavu", "/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/TTF"];
        let face = DIRS.iter().find_map(|d| {
            let file = std::fs::File::open(format!("{d}/DejaVuSansMono.ttf")).ok()?;
            // SAFETY: system font files are replaced, not rewritten in place, by the package manager.
            let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
            FontRef::try_from_slice(Box::leak(Box::new(map))).ok()
        });
        if face.is_none() {
            eprintln!("rtype: DejaVu Sans Mono not found (Alpine: apk add font-dejavu)");
        }
        Mono { face, cache: HashMap::new() }
    }

    fn scale(face: &FontRef<'static>, size: u32) -> PxScale {
        PxScale::from(size as f32 * face.height_unscaled() / face.units_per_em().unwrap_or(2048.0))
    }

    /// Width of every character at this size.
    pub fn advance(&self, size: u32) -> i32 {
        self.face.as_ref().map_or(size as i32 * 3 / 5, |f| {
            f.as_scaled(Self::scale(f, size)).h_advance(f.glyph_id('0')).round() as i32
        })
    }

    pub fn width(&self, size: u32, s: &str) -> i32 {
        self.advance(size) * s.chars().count() as i32
    }

    /// Draws text whose baseline is `size` below `y`.
    pub fn text(&mut self, c: &mut Canvas, x: i32, y: i32, size: u32, s: &str, color: u32) {
        let advance = self.advance(size);
        let Some(face) = &self.face else { return };
        for (n, ch) in s.chars().enumerate() {
            let g = self.cache.entry((ch, size)).or_insert_with(|| {
                let glyph = face.glyph_id(ch).with_scale(Self::scale(face, size));
                let mut bmp = Bitmap { left: 0, top: 0, w: 0, data: Vec::new() };
                if let Some(o) = face.outline_glyph(glyph) {
                    let b = o.px_bounds();
                    (bmp.left, bmp.top, bmp.w) = (b.min.x as i32, b.min.y as i32, b.width() as i32);
                    bmp.data = vec![0; bmp.w as usize * b.height() as usize];
                    o.draw(|x, y, v| {
                        if let Some(d) = bmp.data.get_mut(y as usize * bmp.w as usize + x as usize) {
                            *d = (v.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });
                }
                bmp
            });
            let pen = x + n as i32 * advance;
            for (i, &a) in g.data.iter().enumerate().filter(|p| *p.1 > 0) {
                let (px, py) = (pen + g.left + i as i32 % g.w, y + size as i32 + g.top + i as i32 / g.w);
                if px < 0 || py < 0 || px >= c.w || py >= c.h {
                    continue;
                }
                let d = &mut c.px[(py * c.w + px) as usize];
                let mix = |s: u32| {
                    let (f, b, a) = (color >> s & 255, *d >> s & 255, u32::from(a));
                    ((f * a + b * (255 - a) + 127) / 255) << s
                };
                *d = mix(16) | mix(8) | mix(0);
            }
        }
    }
}
