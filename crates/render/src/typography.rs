use ab_glyph::{point, Font, FontArc, FontRef, FontVec, GlyphId, ScaleFont};
use image::{Pixel, Rgba, RgbaImage};
use pika_domain::*;
use resvg::{tiny_skia, usvg};
use std::cell::OnceCell;

pub struct Fonts<'a> {
    latin: FontArc,
    path: Option<&'a str>,
    fallback: OnceCell<Option<FontArc>>,
}

pub fn font(path: Option<&str>) -> Result<Fonts<'_>> {
    Ok(Fonts {
        latin: FontArc::try_from_slice(include_bytes!("../../../assets/fonts/Lato-Regular.ttf"))
            .map_err(|_| PikaError::Invalid("字体无法解析"))?,
        path,
        fallback: OnceCell::new(),
    })
}

impl Fonts<'_> {
    fn glyph(&self, c: char) -> (&FontArc, GlyphId) {
        let id = self.latin.glyph_id(c);
        if id.0 == 0 {
            // 仅在 Lato 缺字时读取系统字体。TTC 的首个字体未必包含所需字形。
            let fallback = self.fallback.get_or_init(|| {
                // 新版 iOS 的 PingFangUI 使用 cidg 表，轮廓只能由 Core Text 读取。
                #[cfg(target_os = "ios")]
                if self.path?.ends_with("PingFangUI.ttc") {
                    return None;
                }
                let data = std::fs::read(self.path?).ok()?;
                let count = if data.starts_with(b"ttcf") {
                    u32::from_be_bytes(data.get(8..12)?.try_into().ok()?).min(64)
                } else {
                    1
                };
                let index = (0..count)
                    .find(|&i| {
                        FontRef::try_from_slice_and_index(&data, i).is_ok_and(|face| {
                            face.glyph_id('中').0 != 0 && face.glyph_id('简').0 != 0
                        })
                    })
                    .unwrap_or(0);
                FontVec::try_from_vec_and_index(data, index)
                    .ok()
                    .map(FontArc::from)
            });
            if let Some(face) = fallback {
                let alt = face.glyph_id(c);
                if alt.0 != 0 {
                    return (face, alt);
                }
            }
        }
        (&self.latin, id)
    }
}
pub fn label(
    img: &mut RgbaImage,
    font: &Fonts<'_>,
    text: &str,
    a: PixelRect,
    alpha: u8,
    right: bool,
) {
    aligned_label(
        img,
        font,
        text,
        a,
        alpha,
        if right { 1. } else { 0.5 },
        None,
    )
}
pub fn aligned_label(
    img: &mut RgbaImage,
    font: &Fonts<'_>,
    text: &str,
    a: PixelRect,
    alpha: u8,
    align: f32,
    ink: Option<[u8; 3]>,
) {
    if a.w < 2 || a.h < 2 || a.x + a.w > img.width() || a.y + a.h > img.height() || text.is_empty()
    {
        return;
    }
    let ids: Vec<_> = text.chars().take(128).map(|c| font.glyph(c)).collect();
    let advance_at = |(face, id): (&FontArc, GlyphId), size: f32| {
        #[cfg(target_os = "ios")]
        if id.0 == 0 {
            return size * 0.85;
        }
        face.as_scaled(size).h_advance(id)
    };
    let advance: f32 = ids.iter().map(|&pair| advance_at(pair, a.h as f32)).sum();
    let size = a.h as f32 * (a.w as f32 / advance).min(1.);
    let width: f32 = ids.iter().map(|&pair| advance_at(pair, size)).sum();
    let mut x = a.x as f32 + (a.w as f32 - width).max(0.) * align;

    let light: u32 = (0..16)
        .map(|i| {
            let p = img.get_pixel(
                (x as u32 + i * width as u32 / 16).min(img.width() - 1),
                a.y + a.h / 2,
            );
            p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32
        })
        .sum();
    let c = if light > 16 * 1280 { 12 } else { 255 };
    let [red, green, blue] = ink.unwrap_or([c; 3]);
    for ((font, id), _ch) in ids.into_iter().zip(text.chars()) {
        #[cfg(target_os = "ios")]
        if id.0 == 0 {
            let side = advance_at((font, id), size);
            let left = x.round() as u32;
            let top = a.y + (a.h.saturating_sub(side.ceil() as u32)) / 2;
            apple_glyph(_ch, side, |dx, dy, v| {
                if left + dx < a.x + a.w && top + dy < a.y + a.h {
                    img.get_pixel_mut(left + dx, top + dy).blend(&Rgba([
                        red,
                        green,
                        blue,
                        (v as u16 * alpha as u16 / 255) as u8,
                    ]));
                }
            });
            x += side;
            continue;
        }
        let f = font.as_scaled(size);
        let y = a.y as f32 + (a.h as f32 - size) * 0.5 + f.ascent();
        if let Some(g) = font.outline_glyph(id.with_scale_and_position(size, point(x, y))) {
            let b = g.px_bounds();
            g.draw(|dx, dy, v| {
                let (xx, yy) = (b.min.x as i32 + dx as i32, b.min.y as i32 + dy as i32);
                if (a.x..a.x + a.w).contains(&(xx as u32))
                    && (a.y..a.y + a.h).contains(&(yy as u32))
                {
                    img.get_pixel_mut(xx as u32, yy as u32).blend(&Rgba([
                        red,
                        green,
                        blue,
                        (v * alpha as f32).round() as u8,
                    ]));
                }
            });
        }
        x += f.h_advance(id);
    }
}

#[cfg(target_os = "ios")]
fn apple_glyph(ch: char, side: f32, mut paint: impl FnMut(u32, u32, u8)) {
    use core_graphics::{color_space::CGColorSpace, context::CGContext, geometry::CGPoint};
    let px = side.ceil() as usize;
    if px == 0 || px > 4096 {
        return;
    }
    let Ok(font) = core_text::font::new_from_name("PingFangSC-Regular", side as f64) else {
        return;
    };
    let mut chars = [0u16; 2];
    let units = ch.encode_utf16(&mut chars);
    let mut glyphs = [0u16; 2];
    // 两个缓冲区均可容纳该 Unicode 标量的全部 UTF-16 单元。
    if !unsafe {
        font.get_glyphs_for_characters(units.as_ptr(), glyphs.as_mut_ptr(), units.len() as _)
    } {
        return;
    }
    let mut mask = CGContext::create_bitmap_context(
        None,
        px,
        px,
        8,
        px,
        &CGColorSpace::create_device_gray(),
        0,
    );
    mask.set_gray_fill_color(1., 1.);
    let baseline = (px as f64 - font.ascent() + font.descent()) / 2.;
    font.draw_glyphs(&glyphs[..1], &[CGPoint::new(0., baseline)], mask.clone());
    for (i, &v) in mask.data().iter().enumerate() {
        if v != 0 {
            paint((i % px) as u32, (i / px) as u32, v);
        }
    }
}

pub fn logo(img: &mut RgbaImage, name: &str, a: PixelRect) -> Result<u32> {
    let name = name.to_lowercase();
    macro_rules! svg {
        ($n:literal,$file:literal) => {
            (
                $n,
                include_str!(concat!("../../../assets/logos/", $n, "/", $file, ".svg")),
            )
        };
    }
    let Some((_, data)) = [
        svg!("leica", "symbol"),
        svg!("fujifilm", "wordmark"),
        svg!("sony", "wordmark"),
        svg!("nikon", "wordmark"),
        svg!("apple", "symbol"),
        svg!("hasselblad", "wordmark"),
        svg!("canon", "wordmark"),
    ]
    .into_iter()
    .find(|(brand, _)| name.contains(brand)) else {
        return Ok(0);
    };
    let tree = usvg::Tree::from_str(data, &usvg::Options::default())
        .map_err(|_| PikaError::Invalid("品牌 SVG"))?;
    let scale =
        (a.h as f32 * 0.75 / tree.size().height()).min(a.w as f32 * 0.24 / tree.size().width());
    let (w, h) = (
        (tree.size().width() * scale).ceil() as u32,
        (tree.size().height() * scale).ceil() as u32,
    );
    let Some(mut pix) = tiny_skia::Pixmap::new(w, h) else {
        return Ok(0);
    };
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    for (i, p) in pix.pixels().iter().enumerate() {
        let c = p.demultiply();
        img.get_pixel_mut(a.x + i as u32 % w, a.y + (a.h - h) / 2 + i as u32 / w)
            .blend(&Rgba([c.red(), c.green(), c.blue(), c.alpha()]));
    }
    Ok(w + a.w / 40)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_does_not_need_a_system_font() {
        let fonts = font(Some("missing.ttc")).unwrap();
        assert_ne!(fonts.glyph('A').1, GlyphId(0));
        assert!(fonts.fallback.get().is_none());
        assert_eq!(fonts.glyph('中').1, GlyphId(0));
    }

    #[test]
    fn chinese_caption_and_watermark() {
        let override_path = std::env::var("PIKA_TEST_FONT").ok();
        let path = override_path.as_deref().or_else(|| {
            [
                "/System/Library/Fonts/PingFang.ttc",
                "/System/Library/Fonts/STHeiti Medium.ttc",
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ]
            .into_iter()
            .find(|p| std::path::Path::new(p).is_file())
        });
        let Some(path) = path else {
            #[cfg(target_os = "macos")]
            panic!("未找到系统中文字体");
            #[cfg(not(target_os = "macos"))]
            return;
        };
        let fonts = font(Some(path)).unwrap();
        for c in "中文水印摄影".chars() {
            let (face, id) = fonts.glyph(c);
            assert_ne!(id.0, 0);
            assert!(face.outline(id).is_some());
        }
        let mut spec = BorderSpec {
            kind: BorderType::Solid,
            ..Default::default()
        };
        spec.style.font_path = Some(path.into());
        spec.caption.enabled = true;
        spec.caption.text = "中文摄影".into();
        spec.watermark.text = "水印".into();
        spec.watermark.opacity = 255;
        let src = image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(800, 600, Rgba([255; 4])));
        let (img, p) = crate::render_border(src, &spec, 0).unwrap();
        let ink = |r: PixelRect| {
            image::imageops::crop_imm(&img, r.x, r.y, r.w, r.h)
                .to_image()
                .pixels()
                .filter(|p| p[0] < 180)
                .count()
        };
        assert!(ink(p.caption.unwrap()) > 100);
        assert!(ink(p.photo) > 30);
    }
}
