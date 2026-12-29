use super::*;
use image::imageops::FilterType::Triangle;
use pika_domain::devices::{builtin_png, generic, ScreenRect};

pub(super) struct Placement {
    body: DynamicImage,
    area: PixelRect,
    radius: f64,
    phone: bool,
}
pub(super) fn place(spec: &BorderSpec, p: &mut RenderPlan, w: u32, h: u32) -> Result<Placement> {
    let a = &spec.style;
    let phone = if let Some(body) = &a.resolved_body {
        body.phone
    } else if let Some(sel) = &a.device {
        pika_domain::devices::match_device(&pika_domain::devices::REGISTRY, sel, "")
            .map_or(a.phone, |entry| entry.family == "phone")
    } else {
        a.phone
    };
    let mut rect = a
        .resolved_body
        .as_ref()
        .map_or(generic(phone).rect, |b| b.rect);
    rect.validate()?;
    let decode = |bytes: &[u8]| {
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|_| PikaError::Invalid("无法解码机身"))
    };
    let mut body = if let Some(b) = &a.resolved_body {
        decode(&b.png)?
    } else if let Some(path) = a.body_png.as_deref().filter(|_| a.device.is_none()) {
        // 旧草稿只有文件路径，没有标定。沿用旧取景边距，文件失效则恢复通用图。
        match load_body_png(path) {
            Ok(img) => {
                let x = p.photo.x as f64 / p.canvas_width as f64;
                let y = p.photo.y as f64 / p.canvas_height as f64;
                rect = ScreenRect {
                    x,
                    y,
                    w: 1. - 2. * x,
                    h: 1. - 2. * y,
                    radius: 0.,
                };
                img
            }
            Err(_) => decode(builtin_png(phone))?,
        }
    } else {
        decode(builtin_png(phone))?
    };
    if (phone && w > h) || (!phone && h > w) {
        body = body.rotate270();
        rect = ScreenRect {
            x: rect.y,
            y: (1. - rect.x - rect.w).max(0.),
            w: rect.h,
            h: rect.w,
            ..rect
        };
    }
    let stage = p.photo;
    let scale = (stage.w as f64 / body.width() as f64).min(stage.h as f64 / body.height() as f64);
    let bw = (body.width() as f64 * scale).round().max(1.) as u32;
    let bh = (body.height() as f64 * scale).round().max(1.) as u32;
    let area = PixelRect {
        x: stage.x + (stage.w - bw) / 2,
        y: stage.y + (stage.h - bh) / 2,
        w: bw,
        h: bh,
    };
    let axis = |start: f64, len: f64, size: u32| {
        let start_px = ((start * size as f64).round() as u32).min(size - 1);
        (
            start_px,
            ((len * size as f64).round() as u32).clamp(1, size - start_px),
        )
    };
    let (x, w) = axis(rect.x, rect.w, bw);
    let (y, h) = axis(rect.y, rect.h, bh);
    p.photo = PixelRect {
        x: x + area.x,
        y: y + area.y,
        w,
        h,
    };
    p.bottom_px = p.canvas_height - p.photo.y - h;
    Ok(Placement {
        body,
        area,
        radius: rect.radius,
        phone,
    })
}
impl Placement {
    pub(super) fn compose(
        self,
        source: DynamicImage,
        spec: &BorderSpec,
        p: &RenderPlan,
    ) -> Result<RgbaImage> {
        let mut out = RgbaImage::from_pixel(p.canvas_width, p.canvas_height, Rgba(spec.color_rgba));
        let a = self.area;
        let body = self.body.resize_exact(a.w, a.h, Triangle);
        let draw = |o: &mut RgbaImage| imageops::overlay(o, &body, a.x.into(), a.y.into());
        if !self.phone {
            draw(&mut out)
        }
        let r = p.photo;
        // 先裁再缩，避免全景照片 cover 产生超大中间位图。
        let scale = (source.width() as f64 / r.w as f64).min(source.height() as f64 / r.h as f64);
        let cw = (scale * r.w as f64).round().max(1.) as u32;
        let ch = (scale * r.h as f64).round().max(1.) as u32;
        let mut photo = source
            .crop_imm(
                (source.width() - cw) / 2,
                (source.height() - ch) / 2,
                cw,
                ch,
            )
            .resize_exact(r.w, r.h, Triangle)
            .into_rgba8();
        crate::lut::apply_color_adjust(&mut photo, &spec.style.color)?;
        let rad = self.radius * r.w.min(r.h) as f64;
        if rad > 0. {
            for (x, y, pixel) in photo.enumerate_pixels_mut() {
                let dx = (rad - x.min(r.w - x - 1) as f64 - 0.5).max(0.);
                let dy = (rad - y.min(r.h - y - 1) as f64 - 0.5).max(0.);
                if dx * dx + dy * dy > rad * rad {
                    pixel[3] = 0
                }
            }
        }
        imageops::overlay(&mut out, &photo, r.x.into(), r.y.into());
        decorate(&mut out, spec, p)?;
        if self.phone {
            draw(&mut out)
        }
        Ok(out)
    }
}

#[test]
fn rotated_screen_and_phone_cutout() {
    use pika_domain::devices::DeviceBody;
    for phone in [false, true] {
        let (w, h) = if phone { (200, 100) } else { (100, 200) };
        let mut png = std::io::Cursor::new(vec![]);
        let mut body = RgbaImage::new(h, w);
        body.put_pixel(h / 2, w / 2, Rgba([255, 0, 0, 255]));
        body.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let mut spec = BorderSpec {
            kind: BorderType::CameraFlip,
            width_percent: 0.,
            ..Default::default()
        };
        spec.style.resolved_body = Some(DeviceBody {
            phone,
            png: png.into_inner().into(),
            rect: ScreenRect {
                x: 0.1,
                y: 0.2,
                w: 0.6,
                h: 0.5,
                radius: 0.1,
            },
        });
        let src = DynamicImage::ImageRgba8(RgbaImage::from_pixel(w, h, Rgba([0, 255, 0, 255])));
        let (img, p) = render_border(src, &spec, 0).unwrap();
        assert_eq!(p, compute_render_plan(w, h, &spec, 0).unwrap());
        assert_eq!(
            p.photo,
            PixelRect {
                x: p.margin_px + w / 5,
                y: p.margin_px + 3 * h / 10,
                w: w / 2,
                h: h * 6 / 10
            }
        );
        let center = img.get_pixel(p.margin_px + w / 2, p.margin_px + h / 2 - 1);
        assert_eq!(center[0], if phone { 255 } else { 0 });
        assert_eq!(img.get_pixel(p.photo.x, p.photo.y).0, spec.color_rgba);
    }
}
