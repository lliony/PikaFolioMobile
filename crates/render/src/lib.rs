//! 先在原尺寸算边距，再统一缩放边界，避免预览和导出分别舍入产生累积误差。
mod color;
pub use color::convert_srgb;
mod composition;
mod devices;
mod frames;
mod layouts;
pub mod lut;
mod typography;
use composition::decorate;
pub use composition::{apply_edit, compute_collage_plan, render_collage};
pub use frames::{load_body_png, load_png};
use image::{imageops, DynamicImage, Rgba, RgbaImage};
use pika_domain::*;

// 胶片画幅只影响成片，保留用户的非破坏性裁切记录。
fn aperture(w: u32, h: u32, spec: &BorderSpec) -> (u32, u32) {
    if spec.kind != BorderType::FilmScan {
        return (w, h);
    }
    let ratio = if spec.style.film120 {
        1.
    } else if w >= h {
        1.5
    } else {
        2. / 3.
    };
    (
        w.min((h as f64 * ratio).round() as u32),
        h.min((w as f64 / ratio).round() as u32),
    )
}

pub fn compute_render_plan(
    src_w: u32,
    src_h: u32,
    spec: &BorderSpec,
    target_long_edge: u32,
) -> Result<RenderPlan> {
    let mut p = canvas_plan(src_w, src_h, spec, target_long_edge)?;
    if spec.kind == BorderType::CameraFlip {
        devices::place(spec, &mut p, src_w, src_h)?;
    }
    Ok(p)
}

fn canvas_plan(
    src_w: u32,
    src_h: u32,
    spec: &BorderSpec,
    target_long_edge: u32,
) -> Result<RenderPlan> {
    use BorderType::*;
    if spec.version != SCHEMA_VERSION
        || src_w == 0
        || src_h == 0
        || src_w.max(src_h) > 1_000_000
        || !(0.0..=100.).contains(&spec.width_percent)
        || !(0.0..=10.).contains(&spec.bottom_ratio)
    {
        return Err(PikaError::Invalid("边框版本、尺寸或比例"));
    }
    let (src_w, src_h) = aperture(src_w, src_h, spec);
    let short = src_w.min(src_h) as f64;
    let pad = if spec.kind == None {
        0
    } else {
        (short * spec.width_percent / 100.).round() as u32
    };
    let pad = match spec.kind {
        Floating | Torn | FilmScan | Travel | Journey | CameraFlip | FujiRecipe | Popout => {
            pad + (short * 0.045).ceil() as u32
        }
        _ => pad,
    };
    let bottom = match spec.kind {
        None | Solid | Brand | Film => pad,
        Polaroid => (pad as f64 * spec.bottom_ratio).round() as u32,
        Poster => (3 * pad).max((short * 0.16).round() as u32),
        Travel | FujiRecipe => pad + (short * 0.19) as u32,
        _ => pad,
    };
    let cap = if spec.caption.enabled {
        (short * 0.095).round() as u32
    } else {
        0
    };
    let overlay = spec.kind == None;
    let w = src_w + 2 * pad;
    let h = src_h + pad + bottom + if overlay { 0 } else { cap };
    let longest = w.max(h);
    let scale = if target_long_edge == 0 {
        1.0
    } else {
        f64::from(longest.min(target_long_edge)) / f64::from(longest)
    };
    let px = |v: u32| (f64::from(v) * scale).round() as u32;
    let (cw, ch) = (px(w).max(1), px(h).max(1));
    let x = px(pad).min(cw - 1);
    let y = px(pad).min(ch - 1);
    let photo = PixelRect {
        x,
        y,
        w: px(pad + src_w).saturating_sub(x).max(1),
        h: px(pad + src_h).saturating_sub(y).max(1),
    };
    let end = y + photo.h;
    let cap_h = px(cap).min(if overlay { photo.h } else { ch - end });
    let caption = (cap_h > 0).then(|| PixelRect {
        x,
        y: if overlay { end - cap_h } else { end },
        w: photo.w,
        h: cap_h,
    });
    Ok(RenderPlan {
        canvas_width: cw,
        canvas_height: ch,
        photo,
        caption,
        margin_px: x,
        bottom_px: ch - end,
    })
}

pub fn render_border(
    source: DynamicImage,
    spec: &BorderSpec,
    edge: u32,
) -> Result<(RgbaImage, RenderPlan)> {
    let mut plan = canvas_plan(source.width(), source.height(), spec, edge)?;
    let (w, h) = (plan.canvas_width, plan.canvas_height);
    if u64::from(w) * u64::from(h) > 50_000_000 || w.max(h) > 65535 {
        return Err(PikaError::Invalid("画布超过内存或编码上限"));
    }
    if spec.kind == BorderType::CameraFlip {
        let layout = devices::place(spec, &mut plan, source.width(), source.height())?;
        return Ok((layout.compose(source, spec, &plan)?, plan));
    }
    let (aw, ah) = aperture(source.width(), source.height(), spec);
    let source = if (aw, ah) == (source.width(), source.height()) {
        source
    } else {
        source.crop_imm(
            (source.width() - aw) / 2,
            (source.height() - ah) / 2,
            aw,
            ah,
        )
    };
    let rect = plan.photo;
    let mut photo = if rect.w == source.width() && rect.h == source.height() {
        source.into_rgba8()
    } else {
        source
            .resize_exact(rect.w, rect.h, imageops::FilterType::Triangle)
            .into_rgba8()
    };
    lut::apply_color_adjust(&mut photo, &spec.style.color)?;
    if spec.kind == BorderType::None {
        decorate(&mut photo, spec, &plan)?;
        return Ok((photo, plan));
    }
    let mut out = RgbaImage::from_pixel(w, h, Rgba(spec.color_rgba));
    if spec.kind == BorderType::Film && rect.y >= 4 {
        let perforation = if spec.color_rgba[1] > 180 {
            Rgba([32, 32, 32, 255])
        } else {
            Rgba([255; 4])
        };
        let hole = (rect.y / 2).max(1);
        let pitch = hole * 3;
        for left in (hole..w.saturating_sub(hole)).step_by(pitch as usize) {
            for i in 0..hole {
                for j in 0..hole {
                    let y = rect.y / 4 + j;
                    for row in [y, h - 1 - y] {
                        out.put_pixel(left + i, row, perforation)
                    }
                }
            }
        }
    }
    frames::compose(&mut out, photo, spec, &plan)?;
    decorate(&mut out, spec, &plan)?;
    Ok((out, plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journey_watermark_stays_on_photo() {
        let mut spec = BorderSpec {
            kind: BorderType::Journey,
            ..Default::default()
        };
        let src = DynamicImage::ImageRgba8(RgbaImage::from_pixel(480, 360, Rgba([0, 0, 0, 255])));
        let (base, _) = render_border(src.clone(), &spec, 0).unwrap();
        spec.watermark.text = "Studio".into();
        spec.watermark.opacity = 255;
        let (marked, _) = render_border(src, &spec, 0).unwrap();
        let mut count = 0;
        for (before, after) in base.pixels().zip(marked.pixels()) {
            if before != after {
                assert_eq!(before[0], 0);
                count += 1;
            }
        }
        assert!(count > 10);
    }

    #[test]
    fn film_scan_uses_selected_aperture() {
        let mut spec = BorderSpec {
            kind: BorderType::FilmScan,
            ..Default::default()
        };
        for (film120, expected) in [(false, (300, 200)), (true, (240, 240))] {
            spec.style.film120 = film120;
            let (_, plan) = render_border(DynamicImage::new_rgb8(300, 240), &spec, 0).unwrap();
            assert_eq!((plan.photo.w, plan.photo.h), expected);
        }
    }
    #[test]
    fn dimensions_and_pixels() {
        for (kind, bottom) in [
            (BorderType::None, 0),
            (BorderType::Solid, 10),
            (BorderType::Film, 10),
            (BorderType::Polaroid, 22),
            (BorderType::Brand, 20),
            (BorderType::Poster, 30),
        ] {
            let mut spec = BorderSpec {
                kind,
                width_percent: 10.,
                ..Default::default()
            };
            spec.caption.enabled = kind == BorderType::Brand;
            let src =
                DynamicImage::ImageRgba8(RgbaImage::from_pixel(150, 100, Rgba([42, 80, 96, 255])));
            let (img, p) = render_border(src, &spec, 0).unwrap();
            let m = if kind == BorderType::None { 0 } else { 10 };
            assert_eq!(img.dimensions(), (150 + 2 * m, 100 + m + bottom));
            assert_eq!(
                p.photo,
                PixelRect {
                    x: m,
                    y: m,
                    w: 150,
                    h: 100
                }
            );
            assert_eq!(img.get_pixel(m, m)[0], 42);
            if m > 0 {
                assert_eq!(img.get_pixel(m - 1, m)[0], 255)
            }
            if spec.caption.enabled {
                assert_eq!(
                    p.caption.unwrap(),
                    PixelRect {
                        x: 10,
                        y: 110,
                        w: 150,
                        h: 10
                    }
                )
            }
        }
    }
    #[test]
    fn scaled_bounds() {
        for (w, h) in [(4001, 3000), (1, 900), (307, 991), (1, 1)] {
            for edge in [1, 2, 37, 513, 10000] {
                let p = compute_render_plan(
                    w,
                    h,
                    &BorderSpec {
                        kind: BorderType::Solid,
                        width_percent: 10.,
                        ..Default::default()
                    },
                    edge,
                )
                .unwrap();
                assert!(p.canvas_width.max(p.canvas_height) <= edge);
                let r = p.photo;
                assert!(
                    r.w > 0
                        && r.h > 0
                        && r.x + r.w <= p.canvas_width
                        && r.y + r.h <= p.canvas_height
                );
                assert!(r.x.abs_diff(p.canvas_width - r.x - r.w) <= 1);
                assert!(r.y.abs_diff(p.canvas_height - r.y - r.h) <= 1);
            }
        }
    }
    #[test]
    fn invalid_or_unsupported() {
        for spec in [
            BorderSpec {
                version: 0,
                ..Default::default()
            },
            BorderSpec {
                width_percent: f64::NAN,
                ..Default::default()
            },
        ] {
            assert!(compute_render_plan(1, 1, &spec, 0).is_err())
        }
        assert!(compute_render_plan(0, 1, &Default::default(), 0).is_err())
    }

    #[test]
    fn scaled_photo_matches_pixels_on_odd_canvas() {
        for kind in [BorderType::Brand, BorderType::Solid, BorderType::Polaroid] {
            let mut spec = BorderSpec {
                kind,
                width_percent: 7.5,
                ..Default::default()
            };
            spec.caption.enabled = kind == BorderType::Brand;
            let src =
                DynamicImage::ImageRgba8(RgbaImage::from_pixel(331, 197, Rgba([0, 0, 0, 255])));
            let (img, p) = render_border(src, &spec, 139).unwrap();
            let r = p.photo;
            assert_eq!(img.width(), 139);
            let scale = 139.0 / 361.0;
            assert!((r.x as f64 - 15.0 * scale).abs() <= 1.0);
            assert!((r.w as f64 - 331.0 * scale).abs() <= 1.0);
            assert!((r.h as f64 - 197.0 * scale).abs() <= 1.0);
            for (x, y, pixel) in img.enumerate_pixels() {
                let inside = (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y);
                assert_eq!(pixel[0] == 0, inside);
            }
        }
    }
}

/// 逐行比较 9×8 灰度缩略图，最高位对应左上角。
pub fn dhash(image: &DynamicImage) -> i64 {
    let gray = image
        .resize_exact(9, 8, imageops::FilterType::Triangle)
        .to_luma8();
    gray.as_raw()
        .as_chunks::<9>()
        .0
        .iter()
        .flat_map(|row| row.windows(2))
        .fold(0i64, |bits, pair| {
            (bits << 1) | i64::from(pair[0] > pair[1])
        })
}

#[test]
fn difference_hash() {
    for (reverse, expected) in [(true, -1), (false, 0)] {
        let img = image::GrayImage::from_fn(9, 8, |x, _| {
            image::Luma([if reverse { 8 - x as u8 } else { x as u8 }])
        });
        assert_eq!(dhash(&DynamicImage::ImageLuma8(img)), expected)
    }
}
