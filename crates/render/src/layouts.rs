use image::{imageops, Pixel, Rgba, RgbaImage};
use pika_domain::*;
pub fn plan(n: usize, s: &CollageSpec) -> Result<CollagePlan> {
    use CollageLayout::*;
    let edge = s.long_edge;
    let m = s.margin;
    let g = s.gap;
    let bad = PikaError::Invalid("布局数量、图层参数或留白不合适");
    if edge <= m * 2 + g * 2 + 4
        || (!s.aspects.is_empty()
            && (s.aspects.len() != n || s.aspects.iter().any(|a| !a.is_finite() || *a <= 0.)))
    {
        return Err(bad);
    }
    let inner = edge - 2 * m;
    let mut cells = Vec::new();
    let mut width = edge;
    let mut height = edge;
    let ratios: Vec<_> = (0..n)
        .map(|i| s.aspects.get(i).copied().unwrap_or(4. / 3.).clamp(0.2, 5.))
        .collect();
    match s.layout {
        Magazine => {
            if n != 3 {
                return Err(bad);
            }
            height = inner * 3 / 4 + 2 * m;
            let w = (inner - g) * 3 / 5;
            let h = height - 2 * m;
            cells.push(PixelRect { x: m, y: m, w, h });
            for i in 0..2 {
                cells.push(PixelRect {
                    x: m + w + g,
                    y: m + i * ((h - g) / 2 + g),
                    w: inner - g - w,
                    h: (h - g + i) / 2,
                });
            }
        }
        BackdropStrip => {
            if n > 7 || inner <= (n as u32 - 2) * g + n as u32 {
                return Err(bad);
            }
            height = inner * 2 / 3 + 2 * m;
            cells.push(PixelRect {
                x: 0,
                y: 0,
                w: width,
                h: height,
            });
            let w = (inner - (n as u32 - 2) * g) / (n as u32 - 1);
            let h = (height - 2 * m).min(w * 5 / 4);
            for i in 0..n as u32 - 1 {
                cells.push(PixelRect {
                    x: m + i * (w + g),
                    y: (height - h) / 2,
                    w,
                    h,
                });
            }
        }
        Freeform => {
            if edge > 6144 || (!s.layers.is_empty() && s.layers.len() != n) {
                return Err(bad);
            }
            let cols = (n as f64).sqrt().ceil() as usize;
            for i in 0..n {
                let default = Layer {
                    x: ((i % cols) as f64 + 0.5) / cols as f64,
                    y: ((i / cols) as f64 + 0.5) / cols as f64,
                    scale: 0.92 / cols as f64,
                    degrees: 0.,
                };
                let l = s.layers.get(i).unwrap_or(&default);
                if ![l.x, l.y, l.scale].iter().all(|v| (0.0..=1.).contains(v))
                    || !l.degrees.is_finite()
                    || l.scale == 0.
                {
                    return Err(bad);
                }
                let w = (inner as f64 * l.scale).round().max(1.) as u32;
                let pos = |v: f64| {
                    m + ((inner as f64 * v) as u32)
                        .saturating_sub(w / 2)
                        .min(inner - w)
                };
                cells.push(PixelRect {
                    x: pos(l.x),
                    y: pos(l.y),
                    w,
                    h: w,
                })
            }
        }
        Auto | Masonry => {
            let cols = (n as f64).sqrt().round() as usize;
            if inner <= cols as u32 * (g + 1) {
                return Err(bad);
            }
            let gap = g as f64;
            let mut boxes = vec![];
            let high = if s.layout == Masonry {
                let w = (inner - (cols as u32 - 1) * g) as f64 / cols as f64;
                let mut ys = vec![0.; cols];
                for ratio in ratios {
                    let col = (0..cols)
                        .min_by(|&a, &b| f64::total_cmp(&ys[a], &ys[b]))
                        .unwrap();
                    let h = w / ratio;
                    boxes.push((col as f64 * (w + gap), ys[col], w, h));
                    ys[col] += h + gap;
                }
                ys.into_iter().fold(0., f64::max) - gap
            } else {
                let mut y = 0.;
                for row in ratios.chunks(cols) {
                    let h = (inner as f64 - gap * (row.len() - 1) as f64) / row.iter().sum::<f64>();
                    let mut x = 0.;
                    for ratio in row {
                        boxes.push((x, y, h * ratio, h));
                        x += h * ratio + gap;
                    }
                    y += h + gap;
                }
                y - gap
            };
            let scale = (inner as f64 / high).min(1.);
            let px = |x: f64| (x * scale).round() as u32;
            width = px(inner as f64) + 2 * m;
            height = px(high) + 2 * m;
            for (x, y, w, h) in boxes {
                cells.push(PixelRect {
                    x: m + px(x),
                    y: m + px(y),
                    w: px(x + w) - px(x),
                    h: px(y + h) - px(y),
                })
            }
        }
        _ => return Err(bad),
    }
    if width * height > 24_000_000
        || cells
            .iter()
            .any(|r| r.w == 0 || r.h == 0 || r.x + r.w > width || r.y + r.h > height)
    {
        return Err(bad);
    }
    Ok(CollagePlan {
        width,
        height,
        cells,
    })
}
pub fn place(out: &mut RgbaImage, tile: RgbaImage, s: &CollageSpec, i: usize, r: PixelRect) {
    if s.layout == CollageLayout::BackdropStrip {
        if i == 0 {
            *out = crate::frames::blur(&tile, r.w, r.h);
            return;
        }
        let b = (r.w.min(r.h) / 36).max(1);
        for y in r.y.saturating_sub(b)..(r.y + r.h + b).min(out.height()) {
            for x in r.x.saturating_sub(b)..(r.x + r.w + b).min(out.width()) {
                out.put_pixel(x, y, Rgba([255; 4]))
            }
        }
    }
    if s.layout != CollageLayout::Freeform {
        imageops::overlay(out, &tile, r.x.into(), r.y.into());
        return;
    }
    let deg = s
        .layers
        .get(i)
        .map_or(if i.is_multiple_of(2) { -6. } else { 6. }, |l| l.degrees);
    let (sin, cos) = deg.to_radians().sin_cos();
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    for y in cy.saturating_sub(r.h)..(cy + r.h).min(out.height()) {
        for x in cx.saturating_sub(r.w)..(cx + r.w).min(out.width()) {
            let (dx, dy) = (x as f64 - cx as f64, y as f64 - cy as f64);
            let u = (dx * cos + dy * sin).round() as i32 + (r.w / 2) as i32;
            let v = (dy * cos - dx * sin).round() as i32 + (r.h / 2) as i32;
            if let Some(c) = tile.get_pixel_checked(u as u32, v as u32) {
                out.get_pixel_mut(x, y).blend(c)
            }
        }
    }
}
