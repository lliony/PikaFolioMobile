use crate::typography::{font, label};
use image::{
    imageops::{self, FilterType::Triangle},
    DynamicImage, ImageDecoder, Pixel, Rgba, RgbaImage,
};
use pika_domain::*;
use std::io::Read;

pub fn load_png(path: &str) -> Result<DynamicImage> {
    const MAX: u64 = 10 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err(PikaError::Invalid("PNG 超过 10 MiB"));
    }
    let err = |e: image::ImageError| PikaError::Decode(e.to_string());
    let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes)).map_err(err)?;
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > 16_000_000 {
        return Err(PikaError::Invalid("PNG 超过 16MP"));
    }
    DynamicImage::from_decoder(decoder).map_err(err)
}
pub fn load_body_png(path: &str) -> Result<DynamicImage> {
    let image = load_png(path)?.into_rgba8();
    if !image.pixels().any(|p| p[3] < 255) || !image.pixels().any(|p| p[3] > 0) {
        return Err(PikaError::Invalid("机身 PNG 需要透明区域和可见内容"));
    }
    Ok(DynamicImage::ImageRgba8(image))
}
pub fn blur(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let small = DynamicImage::ImageRgba8(src.clone()).resize_to_fill(
        (w / 8).max(1),
        (h / 8).max(1),
        Triangle,
    );
    small
        .blur(w.min(h) as f32 / 260. + 0.5)
        .resize_exact(w, h, Triangle)
        .into_rgba8()
}
fn noise(x: u32, y: u32) -> u8 {
    let n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263));
    ((n ^ (n >> 13)).wrapping_mul(1274126177) >> 24) as u8
}
fn dot(out: &mut RgbaImage, x: u32, y: u32, r: u32, c: [u8; 4]) {
    for j in y.saturating_sub(r)..=(y + r).min(out.height() - 1) {
        for i in x.saturating_sub(r)..=(x + r).min(out.width() - 1) {
            if i.abs_diff(x).pow(2) + j.abs_diff(y).pow(2) <= r * r {
                out.put_pixel(i, j, Rgba(c))
            }
        }
    }
}
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let a = (x.abs() - w / 2. + r).max(0.);
    let b = (y.abs() - h / 2. + r).max(0.);
    (a * a + b * b).sqrt() - r
}
pub fn compose(
    out: &mut RgbaImage,
    mut photo: RgbaImage,
    s: &BorderSpec,
    p: &RenderPlan,
) -> Result<()> {
    use BorderType::*;
    let (w, h) = out.dimensions();
    let r = p.photo;
    let m = r.x.min(r.y);
    let a = &s.style;
    if m < 2 || r.w.min(r.h) < 8 {
        imageops::overlay(out, &photo, r.x.into(), r.y.into());
        return Ok(());
    }
    let short = r.w.min(r.h);
    let paper = [244, 239, 227, 255];
    let dark = [30, 31, 32, 255];
    let red = [179, 65, 42, 255];
    let base = p.caption.map_or(r.y + r.h, |c| c.y + c.h);
    let footer = h - base;
    let font = font(a.font_path.as_deref())?;
    let text = |img: &mut RgbaImage, t: &str, x, y, w, h| {
        label(img, &font, t, PixelRect { x, y, w, h }, 255, false)
    };
    match s.kind {
        Floating => *out = blur(&photo, w, h),
        Torn => {
            for (x, y, c) in out.enumerate_pixels_mut() {
                let n = noise(x, y) % 11;
                *c = Rgba([249 - n, 244 - n, 231 - n, 255])
            }
        }
        FilmScan => {
            for (x, y, c) in out.enumerate_pixels_mut() {
                *c = Rgba([25, 21, 18, 255]);
                if y < m || y >= h - m {
                    let pitch = m.max(4);
                    let yy = if y < m { y } else { h - 1 - y };
                    if !a.film120
                        && (pitch / 5..pitch * 4 / 5).contains(&(x % pitch))
                        && (m / 6..m / 2).contains(&yy)
                    {
                        *c = Rgba([235, 225, 201, 255])
                    }
                    if yy == m - 1 {
                        *c = Rgba([140, 80, 34, 255])
                    }
                }
            }
            text(
                out,
                if a.film120 {
                    "120    /    6 × 6       •       04"
                } else {
                    "135    /    36       •       04A"
                },
                m,
                m / 2,
                r.w,
                m / 2,
            );
            text(
                out,
                "▼    04     •     COLOR NEGATIVE     •     05    ▼",
                m,
                h - m,
                r.w,
                m / 2,
            );
        }
        Travel => {
            for c in out.pixels_mut() {
                *c = Rgba(paper)
            }
            for x in (m..w - m).step_by((m / 4).max(2) as usize) {
                dot(out, x, base + footer / 10, m / 36, red)
            }
            let rad = (footer / 3).min(r.w / 6);
            let cx = w - m - rad;
            let cy = base + footer / 2;
            dot(out, cx, cy, rad, red);
            dot(out, cx, cy, rad.saturating_sub((m / 18).max(1)), paper);
            text(out, "AIR MAIL", cx - rad, cy - rad / 4, rad * 2, rad / 2);
            text(
                out,
                "POSTCARD    /    BON VOYAGE",
                m,
                base + footer / 4,
                r.w * 2 / 3,
                footer / 4,
            );
            text(
                out,
                a.date.as_deref().unwrap_or("TRAVEL JOURNAL"),
                m,
                base + footer / 2,
                r.w * 2 / 3,
                footer / 5,
            );
        }
        Journey => {
            let zoom = a.zoom.unwrap_or(1.08);
            if !(1.0..=8.).contains(&zoom)
                || ![a.pan_x, a.pan_y].iter().all(|v| (-1.0..=1.).contains(v))
            {
                return Err(PikaError::Invalid("窗景缩放或位移"));
            }
            let cw = (r.w as f64 / zoom).round().max(1.) as u32;
            let ch = (r.h as f64 / zoom).round().max(1.) as u32;
            let x = ((r.w - cw) as f64 * (1. + a.pan_x) / 2.) as u32;
            let y = ((r.h - ch) as f64 * (1. + a.pan_y) / 2.) as u32;
            photo = imageops::resize(
                &imageops::crop_imm(&photo, x, y, cw, ch).to_image(),
                r.w,
                r.h,
                Triangle,
            );
        }
        CameraFlip => {
            for c in out.pixels_mut() {
                *c = Rgba(dark)
            }
            if a.phone {
                dot(out, w / 2, m / 2, m / 4, [7, 8, 9, 255]);
                dot(out, w / 2, m / 2, m / 9, [54, 79, 106, 255]);
            } else {
                dot(out, w - m, m / 2, m / 3, [80, 82, 83, 255]);
                dot(out, w - m, m / 2, m / 5, red);
                text(
                    out,
                    "P I K A     /     DIGITAL CAMERA",
                    m,
                    m / 4,
                    r.w / 2,
                    m / 2,
                );
                for y in m..h - m {
                    if y % 4 == 0 {
                        for x in 0..m / 2 {
                            out.put_pixel(x, y, Rgba([59, 58, 56, 255]))
                        }
                    }
                }
            }
        }
        FujiRecipe => {
            text(
                out,
                a.recipe.as_deref().unwrap_or("CLASSIC CHROME"),
                m,
                base + footer / 8,
                r.w * 2 / 3,
                footer / 3,
            );
            for (i, c) in [
                [48, 66, 63, 255],
                [120, 143, 145, 255],
                [225, 183, 121, 255],
                [157, 73, 54, 255],
            ]
            .into_iter()
            .enumerate()
            {
                dot(
                    out,
                    m + r.w * (74 + i as u32 * 7) / 100,
                    base + footer / 3,
                    (r.w / 40).min(footer / 10),
                    c,
                )
            }
            text(
                out,
                a.parameters
                    .as_deref()
                    .unwrap_or("DR 400    /    H -1    S +2    COLOR +1    WB 5200K"),
                m,
                base + footer / 2,
                r.w,
                footer / 4,
            );
        }
        _ => {}
    }
    if matches!(s.kind, Floating | Journey | Torn | Popout | CameraFlip) {
        let rad = match s.kind {
            Journey => short / 4,
            CameraFlip if a.phone => short / 10,
            _ => short / 40,
        }
        .max(1);
        let dist = |x: u32, y: u32| {
            rounded(
                x as f32 - r.w as f32 / 2. - r.x as f32,
                y as f32 - r.h as f32 / 2. - r.y as f32,
                r.w as f32,
                r.h as f32,
                rad as f32,
            )
        };
        for (x, y, c) in out.enumerate_pixels_mut() {
            let d = dist(x, y);
            let shadow = (1. - dist(x, y.saturating_sub(m / 5)).max(0.) / m as f32).clamp(0., 1.);
            c.blend(&Rgba([0, 0, 0, (shadow * shadow * 110.) as u8]));
            if s.kind == Journey {
                let v = if d < m as f32 * 0.1 {
                    59
                } else if d < m as f32 * 0.24 {
                    148
                } else if d < m as f32 * 0.5 {
                    219
                } else {
                    240
                };
                *c = Rgba([v, v, v, 255]);
            }
            if s.kind == Popout && y >= r.y + r.h && p.caption.is_some() {
                *c = Rgba(s.color_rgba);
            } else if s.kind == Popout && d < m as f32 * 0.24 {
                *c = Rgba([255; 4]);
            }
        }
        // 破框六层从下到上依次为底纸、框影、白框、照片、前景投影、蒙版前景。
        let original = (s.kind == Popout && a.mask_png.is_some()).then(|| photo.clone());
        for (x, y, c) in photo.enumerate_pixels_mut() {
            let d = dist(x + r.x, y + r.y);
            if s.kind == Torn {
                let n = (noise(x / 12, 0) as u32
                    + noise(x / 3, 1) as u32 / 2
                    + (noise(x, y) % 8) as u32)
                    * m
                    / 2200;
                let edge = y.min(r.h - 1 - y);
                if edge < n {
                    c[3] = 0
                } else if edge < n + 2 {
                    *c = Rgba([255; 4])
                }
            } else {
                c[3] = (c[3] as f32 * (0.5 - d).clamp(0., 1.)) as u8;
            }
        }
        if let (Some(src), Some(path)) = (original, &a.mask_png) {
            let mask = load_png(path)?
                .resize_exact(r.w, r.h, Triangle)
                .into_rgba8();
            let alpha = mask.pixels().any(|c| c[3] != 255);
            imageops::overlay(out, &photo, r.x.into(), r.y.into());
            let lift = m * 2 / 3;
            for (x, y, c) in src.enumerate_pixels() {
                let v = mask.get_pixel(x, y);
                let opacity = if alpha { v[3] } else { v[0] };
                let mut fg = *c;
                fg[3] = (opacity as u16 * c[3] as u16 / 255) as u8;
                out.get_pixel_mut(x + r.x, y + r.y - lift / 2)
                    .blend(&Rgba([0, 0, 0, fg[3] / 3]));
                out.get_pixel_mut(x + r.x, y + r.y - lift).blend(&fg);
            }
            return Ok(());
        }
    }
    imageops::overlay(out, &photo, r.x.into(), r.y.into());
    if s.kind == CameraFlip {
        if let Some(path) = &a.body_png {
            imageops::overlay(
                out,
                &load_body_png(path)?.resize_exact(w, h, Triangle),
                0,
                0,
            )
        }
    }
    Ok(())
}
