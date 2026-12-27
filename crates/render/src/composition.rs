use crate::typography::{font, label, logo};
use image::{imageops, DynamicImage, Rgba, RgbaImage};
use pika_domain::*;

pub fn apply_edit(src: DynamicImage, edit: &EditState) -> Result<DynamicImage> {
    edit.validate()?;
    if src.width() == 0 || src.height() == 0 {
        return Err(PikaError::Invalid("空图"));
    }
    let src = match edit.rotation_deg {
        90 => src.rotate90(),
        180 => src.rotate180(),
        270 => src.rotate270(),
        _ => src,
    };
    let r = edit.crop;
    if r == NormalizedRect::default() {
        return Ok(src);
    }
    let bounds = |v: f64, d: f64, n: u32| {
        let start = ((v * n as f64).round() as u32).min(n - 1);
        let stop = (((v + d) * n as f64).round() as u32).clamp(start + 1, n);
        (start, stop - start)
    };
    let (x, w) = bounds(r.x, r.w, src.width());
    let (y, h) = bounds(r.y, r.h, src.height());
    Ok(src.crop_imm(x, y, w, h))
}

pub fn compute_collage_plan(count: usize, s: &CollageSpec) -> Result<CollagePlan> {
    if !(2..=20).contains(&count)
        || !(16..=8192).contains(&s.long_edge)
        || s.margin > s.long_edge
        || s.gap > s.long_edge
    {
        return Err(PikaError::Invalid("拼图数量或尺寸"));
    }
    let n = count as u32;
    let (cols, rows) = match s.layout {
        CollageLayout::Grid => {
            let c = (n as f64).sqrt().ceil() as u32;
            (c, n.div_ceil(c))
        }
        CollageLayout::Strip if s.vertical => (1, n),
        CollageLayout::Strip => (n, 1),
        _ => return crate::layouts::plan(count, s),
    };
    let steps = cols.max(rows);
    let available = s
        .long_edge
        .saturating_sub(2 * s.margin + (steps - 1) * s.gap);
    if available < steps {
        return Err(PikaError::Invalid("留白或间距过大"));
    }
    let edge = available / steps;
    // 长图统一短边为一个格宽，避免照片被压扁。网格各边界按比例分配余数。
    let axis = |index: u32, total: u32| {
        if total == 1 && s.layout == CollageLayout::Strip {
            return (s.margin, edge);
        }
        let start = index * available / steps;
        (
            s.margin + start + index * s.gap,
            (index + 1) * available / steps - start,
        )
    };
    let extent = |total| {
        let (x, w) = axis(total - 1, total);
        x + w + s.margin
    };
    let (width, height) = (extent(cols), extent(rows));
    if width * height > 24_000_000 {
        return Err(PikaError::Invalid("拼图超过 24MP"));
    }
    let cells = (0..n)
        .map(|i| {
            let (x, w) = axis(i % cols, cols);
            let (y, h) = axis(i / cols, rows);
            PixelRect { x, y, w, h }
        })
        .collect();
    Ok(CollagePlan {
        width,
        height,
        cells,
    })
}

pub fn render_collage(
    count: usize,
    s: &CollageSpec,
    mut load: impl FnMut(usize) -> Result<DynamicImage>,
) -> Result<(RgbaImage, CollagePlan)> {
    let mut measured = s.clone();
    if matches!(s.layout, CollageLayout::Auto | CollageLayout::Masonry)
        && s.aspects.is_empty()
        && (2..=20).contains(&count)
    {
        for i in 0..count {
            let src = load(i)?;
            measured
                .aspects
                .push(src.width() as f64 / src.height() as f64);
        }
    }
    let p = compute_collage_plan(count, &measured)?;
    let mut out = RgbaImage::from_pixel(p.width, p.height, Rgba(s.background));
    for (i, r) in p.cells.iter().enumerate() {
        let src = load(i)?;
        let (w, h) = (src.width(), src.height());
        if w == 0 || h == 0 {
            return Err(PikaError::Invalid("空图"));
        }
        let scale = (w as f64 / r.w as f64).min(h as f64 / r.h as f64);
        let cw = ((scale * r.w as f64).round() as u32).clamp(1, w);
        let ch = ((scale * r.h as f64).round() as u32).clamp(1, h);
        let tile = src
            .crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch)
            .resize_exact(r.w, r.h, imageops::FilterType::Triangle);
        crate::layouts::place(&mut out, tile.into_rgba8(), s, i, *r);
    }
    Ok((out, p))
}

pub(super) fn decorate(img: &mut RgbaImage, s: &BorderSpec, p: &RenderPlan) -> Result<()> {
    let font = font(s.style.font_path.as_deref())?;
    if let Some(mut area) = p.caption {
        if s.kind == BorderType::Brand {
            let inset = logo(
                img,
                s.style.brand.as_deref().unwrap_or(&s.caption.text),
                area,
            )?;
            area.x += inset;
            area.w -= inset;
        }
        if s.kind == BorderType::None && !s.caption.text.is_empty() {
            for y in area.y..area.y + area.h {
                for x in area.x..area.x + area.w {
                    image::Pixel::blend(img.get_pixel_mut(x, y), &Rgba([0, 0, 0, 165]));
                }
            }
        }
        let lines: Vec<_> = s.caption.text.lines().take(2).collect();
        for (i, line) in lines.iter().enumerate() {
            let h = area.h / lines.len() as u32;
            label(
                img,
                &font,
                line,
                PixelRect {
                    y: area.y + i as u32 * h,
                    h,
                    ..area
                },
                255,
                false,
            );
        }
    }
    let m = &s.watermark;
    if m.text.is_empty() && s.style.watermark_png.is_none() {
        return Ok(());
    }
    let r = p.photo;
    let bottom = p.caption.map_or(r.y + r.h, |a| a.y + a.h);
    let outside = m.outside && p.canvas_height - bottom >= 8;
    // 内侧水印避开圆角切掉的照片区域。
    let pad = r.w.min(r.h)
        / match s.kind {
            BorderType::Journey if !outside => 11,
            BorderType::CameraFlip if !outside && s.style.phone => 22,
            _ => 40,
        };
    let end = if outside {
        p.canvas_height
    } else {
        p.caption.map_or(r.y + r.h, |a| a.y).saturating_sub(pad)
    };
    let h = if outside {
        end - bottom
    } else {
        end.saturating_sub(r.y)
    }
    .min((r.w.min(r.h) / 22).max(10));
    let w = r.w.saturating_sub(2 * pad);
    let a = PixelRect {
        x: r.x + pad,
        y: if outside {
            bottom + (end - bottom - h) / 2
        } else {
            end - h
        },
        w,
        h,
    };
    if let Some(path) = &s.style.watermark_png {
        let mark =
            crate::load_png(path)?.resize((w / 4).max(1), h.max(1), imageops::FilterType::Lanczos3);
        let x = if s.style.watermark_left {
            a.x
        } else {
            a.x + w.saturating_sub(mark.width())
        };
        imageops::overlay(img, &mark, x.into(), a.y.into());
    } else {
        label(img, &font, &m.text, a, m.opacity, true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotate_before_crop() {
        let src = DynamicImage::ImageRgba8(RgbaImage::from_fn(4, 2, |x, y| {
            Rgba([(x + y * 4) as u8, 0, 0, 255])
        }));
        for (rotation_deg, expected) in [
            (0, vec![0, 1, 4, 5]),
            (90, vec![4, 5, 6, 7]),
            (180, vec![7, 6, 3, 2]),
            (270, vec![3, 2, 1, 0]),
        ] {
            let edit = EditState {
                rotation_deg,
                crop: NormalizedRect {
                    w: 0.5,
                    ..Default::default()
                },
                ..Default::default()
            };
            let result = apply_edit(src.clone(), &edit).unwrap().into_rgba8();
            assert_eq!(result.pixels().map(|p| p[0]).collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn watermark_contrast_and_placement() {
        for (tone, outside) in [(0, false), (255, false), (0, true), (255, true)] {
            let bg = Rgba([tone, tone, tone, 255]);
            let src = DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 200, bg));
            let spec = BorderSpec {
                kind: BorderType::Solid,
                color_rgba: bg.0,
                watermark: WatermarkOptions {
                    text: "TEST".into(),
                    opacity: 255,
                    outside,
                },
                ..Default::default()
            };
            let (image, plan) = crate::render_border(src, &spec, 0).unwrap();
            let mut count = 0;
            for (_, y, p) in image.enumerate_pixels() {
                if *p != bg {
                    count += 1;
                    assert_ne!(p[0], tone);
                    assert_eq!(y >= plan.photo.y + plan.photo.h, outside);
                }
            }
            assert!(count > 20);
        }
    }
}
