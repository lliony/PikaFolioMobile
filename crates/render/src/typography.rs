use ab_glyph::{point, Font, FontArc, ScaleFont};
use image::{Pixel, Rgba, RgbaImage};
use pika_domain::*;
use resvg::{tiny_skia, usvg};
pub fn font(path: Option<&str>) -> Result<FontArc> {
    let result = if let Some(path) = path {
        FontArc::try_from_vec(std::fs::read(path)?)
    } else {
        FontArc::try_from_slice(include_bytes!("../../../assets/fonts/Lato-Regular.ttf"))
    };
    result.map_err(|_| PikaError::Invalid("字体无法解析"))
}
pub fn label(
    img: &mut RgbaImage,
    font: &FontArc,
    text: &str,
    a: PixelRect,
    alpha: u8,
    right: bool,
) {
    if a.w < 2 || a.h < 2 || a.x + a.w > img.width() || a.y + a.h > img.height() || text.is_empty()
    {
        return;
    }
    let scaled = font.as_scaled(a.h as f32);
    let ids: Vec<_> = text.chars().take(128).map(|c| font.glyph_id(c)).collect();
    let advance: f32 = ids.iter().map(|&id| scaled.h_advance(id)).sum();
    let size = a.h as f32 * (a.w as f32 / advance).min(1.);
    let f = font.as_scaled(size);
    let width: f32 = ids.iter().map(|&id| f.h_advance(id)).sum();
    let mut x = a.x as f32 + (a.w as f32 - width).max(0.) * if right { 1. } else { 0.5 };
    let y = a.y as f32 + (a.h as f32 - size) * 0.5 + f.ascent();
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
    for id in ids {
        if let Some(g) = font.outline_glyph(id.with_scale_and_position(size, point(x, y))) {
            let b = g.px_bounds();
            g.draw(|dx, dy, v| {
                let (xx, yy) = (b.min.x as i32 + dx as i32, b.min.y as i32 + dy as i32);
                if (a.x..a.x + a.w).contains(&(xx as u32))
                    && (a.y..a.y + a.h).contains(&(yy as u32))
                {
                    img.get_pixel_mut(xx as u32, yy as u32).blend(&Rgba([
                        c,
                        c,
                        c,
                        (v * alpha as f32).round() as u8,
                    ]));
                }
            });
        }
        x += f.h_advance(id);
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
