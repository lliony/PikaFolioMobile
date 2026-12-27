use crate::typography::{aligned_label, font, logo, Fonts};
use image::{imageops, DynamicImage, Pixel, Rgba, RgbaImage};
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
        if s.kind == BorderType::Brand
            && !matches!(
                s.style.caption_layout,
                Some(CaptionLayout::Minimal | CaptionLayout::Centered)
            )
        {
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
        let (title, detail) = s
            .caption
            .text
            .split_once('\n')
            .unwrap_or((&s.caption.text, ""));
        let detail = detail.lines().next().unwrap_or_default();
        let mut draw = |text: &str, a: PixelRect, align: f32| {
            aligned_label(img, &font, text, a, 255, align, None)
        };
        let half = area.w / 2;
        let row = area.h / 2;
        match s.style.caption_layout.unwrap_or(CaptionLayout::Centered) {
            CaptionLayout::Classic => {
                let brand = s.style.brand.as_deref().unwrap_or("");
                let model = if !brand.is_empty()
                    && !title.to_lowercase().contains(&brand.to_lowercase())
                    && area.x == p.photo.x
                {
                    format!("{brand}  {title}")
                } else {
                    title.into()
                };
                let h = area.h * 2 / 3;
                let a = PixelRect {
                    w: half.saturating_sub(area.w / 50),
                    y: area.y + (area.h - h) / 2,
                    h,
                    ..area
                };
                draw(&model, a, 0.);
                draw(
                    detail,
                    PixelRect {
                        x: area.x + area.w - a.w,
                        ..a
                    },
                    1.,
                );
            }
            CaptionLayout::Split => {
                for (i, line) in [title, detail].iter().enumerate() {
                    let (left, right) = line
                        .split_once("  ")
                        .or_else(|| line.split_once(' '))
                        .unwrap_or((line, ""));
                    let a = PixelRect {
                        w: half,
                        h: row,
                        y: area.y + row * i as u32,
                        ..area
                    };
                    draw(left, a, 0.);
                    draw(
                        right.trim(),
                        PixelRect {
                            x: area.x + half,
                            ..a
                        },
                        1.,
                    );
                }
            }
            CaptionLayout::Centered => {
                if detail.is_empty() {
                    draw(title, area, 0.5)
                } else {
                    draw(title, PixelRect { h: row, ..area }, 0.5);
                    draw(
                        detail,
                        PixelRect {
                            h: row,
                            y: area.y + row,
                            ..area
                        },
                        0.5,
                    );
                }
            }
            CaptionLayout::Minimal => draw(
                if detail.is_empty() { title } else { detail },
                PixelRect {
                    h: row,
                    y: area.y + row / 2,
                    ..area
                },
                0.5,
            ),
        }
    }
    watermark(img, &font, s, p)
}

fn watermark(img: &mut RgbaImage, font: &Fonts<'_>, s: &BorderSpec, p: &RenderPlan) -> Result<()> {
    use WatermarkPosition::*;
    use WatermarkStyle::*;
    let m = &s.watermark;
    let style = s.style.watermark_style.unwrap_or(Text);
    if m.text.is_empty() && s.style.watermark_png.is_none() && !matches!(style, FilmDate | Calendar)
    {
        return Ok(());
    }
    let pos = s
        .style
        .watermark_position
        .unwrap_or(match (m.outside, s.style.watermark_left) {
            (true, true) => BorderBl,
            (true, false) => BorderBr,
            (false, true) => Bl,
            _ => Br,
        });
    let column = match pos {
        Tl | Ml | Bl | BorderTl | BorderBl => 0,
        Tc | Mc | Bc | BorderTc | BorderBc => 1,
        _ => 2,
    };
    let row = match pos {
        Tl | Tc | Tr | BorderTl | BorderTc | BorderTr => 0,
        Ml | Mc | Mr => 1,
        _ => 2,
    };
    let r = p.photo;
    let bottom = p.caption.map_or(r.y + r.h, |a| a.y + a.h);
    let band = match pos {
        BorderTl | BorderTc | BorderTr if r.y >= 8 => Some((0, r.y)),
        BorderBl | BorderBc | BorderBr if p.canvas_height.saturating_sub(bottom) >= 8 => {
            Some((bottom, p.canvas_height - bottom))
        }
        _ => None,
    };
    let short = r.w.min(r.h);
    let pad = short
        / match s.kind {
            BorderType::Journey if band.is_none() => 11,
            BorderType::CameraFlip if band.is_none() && s.style.phone => 22,
            _ => 40,
        };
    let (top, available) = band.unwrap_or_else(|| {
        (
            r.y + pad,
            p.caption
                .map_or(r.y + r.h, |a| a.y)
                .saturating_sub(r.y + 2 * pad),
        )
    });
    let h = available.min((short / if style == Text { 22 } else { 15 }).max(10));
    let width = r.w.saturating_sub(2 * pad);
    if h < 2 || width < 2 {
        return Ok(());
    }
    let x = |w| r.x + pad + (width - w) * column / 2;
    let y = if band.is_some() {
        top + (available - h) / 2
    } else {
        top + (available - h) * row / 2
    };
    if let Some(path) = &s.style.watermark_png {
        let mark =
            crate::load_png(path)?.resize((width / 4).max(1), h, imageops::FilterType::Lanczos3);
        imageops::overlay(
            img,
            &mark,
            x(mark.width()).into(),
            (y + (h - mark.height()) / 2).into(),
        );
        return Ok(());
    }
    let mut text = m.text.clone();
    if matches!(style, FilmDate | Calendar) {
        let mut date: String = s
            .style
            .date
            .as_deref()
            .unwrap_or_default()
            .chars()
            .filter(char::is_ascii_digit)
            .take(8)
            .collect();
        if date.len() != 8 {
            date = today_utc()
        }
        text = if style == FilmDate {
            format!("'{} {} {}", &date[2..4], &date[4..6], &date[6..])
        } else {
            format!("{} / {}", &date[4..6], &date[6..])
        };
    }
    let boxed = matches!(style, Pill | Stamp | Calendar);
    let w = if boxed {
        width.min(
            h * (text
                .chars()
                .take(128)
                .map(|c| if c.is_ascii() { 4 } else { 6 })
                .sum::<u32>()
                + 10)
                / 10,
        )
    } else {
        width
    };
    let mut area = PixelRect { x: x(w), y, w, h };
    if boxed {
        let radius = h.min(w) / 2;
        let stroke = (h / 18).max(1);
        for dy in 0..h {
            for dx in 0..w {
                let edge = dx.min(w - 1 - dx);
                let vertical = dy.min(h - 1 - dy);
                let color = match style {
                    Pill if radius.saturating_sub(edge).pow(2)
                        + radius.saturating_sub(vertical).pow(2)
                        <= radius * radius =>
                    {
                        [10, 10, 10, 165]
                    }
                    Stamp if edge.min(vertical) < stroke => [210, 46, 38, 245],
                    Calendar if dy < stroke * 3 => [219, 71, 52, 255],
                    Calendar => [255, 255, 255, 238],
                    _ => continue,
                };
                img.get_pixel_mut(area.x + dx, y + dy).blend(&Rgba(color));
            }
        }
        let inset = (h / 4).min(w / 4);
        area = PixelRect {
            x: area.x + inset,
            y: y + h / 5,
            w: w - 2 * inset,
            h: h - h / 5 * 2,
        };
    }
    let ink = match style {
        FilmDate => Some([255, 105, 36]),
        Stamp => Some([211, 43, 33]),
        Pill => Some([255; 3]),
        _ => None,
    };
    aligned_label(
        img,
        font,
        &text,
        area,
        m.opacity,
        if boxed { 0.5 } else { column as f32 / 2. },
        ink,
    );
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

#[cfg(test)]
mod studio_tests {
    use super::*;
    use std::collections::HashSet;
    fn render(s: &BorderSpec) -> RgbaImage {
        crate::render_border(
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(420, 300, Rgba(s.color_rgba))),
            s,
            0,
        )
        .unwrap()
        .0
    }
    #[test]
    fn four_layouts_invert_ink() {
        use CaptionLayout::*;
        for tone in [0, 255] {
            let mut images = HashSet::new();
            for layout in [Classic, Split, Centered, Minimal] {
                let mut s = BorderSpec {
                    kind: BorderType::Solid,
                    color_rgba: [tone, tone, tone, 255],
                    ..Default::default()
                };
                s.caption.enabled = true;
                s.caption.text = "Leica M11  Lens\n35mm  ISO 200".into();
                s.style.caption_layout = Some(layout);
                let img = render(&s);
                assert!(img.pixels().filter(|p| p[0].abs_diff(tone) > 170).count() > 20);
                assert!(images.insert(img.into_raw()));
            }
        }
    }
    #[test]
    fn five_styles_and_date() {
        use WatermarkStyle::*;
        let mut s = BorderSpec::default();
        s.watermark.text = "Pika".into();
        s.watermark.opacity = 255;
        s.style.date = Some("2026-12-27".into());
        let mut images = HashSet::new();
        for style in [Text, FilmDate, Pill, Stamp, Calendar] {
            s.style.watermark_style = Some(style);
            let img = render(&s);
            assert!(img.pixels().any(|p| p[1] < 150));
            if style == FilmDate {
                assert!(img.pixels().any(|p| p[0] == 255 && p[2] < 70));
                s.style.date = Some("2026-12-28".into());
                assert_ne!(render(&s).as_raw(), img.as_raw());
            }
            assert!(images.insert(img.into_raw()));
        }
    }
    #[test]
    fn nine_inner_six_outer_and_fallback() {
        use WatermarkPosition::*;
        let mut s = BorderSpec::default();
        s.watermark.text = "Test".into();
        s.watermark.opacity = 255;
        for (i, pos) in [
            Tl, Tc, Tr, Ml, Mc, Mr, Bl, Bc, Br, BorderTl, BorderTc, BorderTr, BorderBl, BorderBc,
            BorderBr,
        ]
        .into_iter()
        .enumerate()
        {
            s.kind = BorderType::Solid;
            s.style.watermark_position = Some(pos);
            let img = render(&s);
            let mut pixels = 0;
            for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[0] < 200) {
                assert_eq!((x * 3 / img.width()) as usize, i % 3);
                assert_eq!(!(24..324).contains(&y), i >= 9);
                assert_eq!((y * 3 / img.height()) as usize, [0, 1, 2, 0, 2][i / 3]);
                assert_eq!(p[0], p[1]);
                pixels += 1;
            }
            assert!(pixels > 10);
            if i >= 9 {
                s.kind = BorderType::None;
                let fallback = render(&s);
                s.style.watermark_position = Some([Tl, Tc, Tr, Bl, Bc, Br][i - 9]);
                assert_eq!(fallback.as_raw(), render(&s).as_raw());
            }
        }
    }
}
