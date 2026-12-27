//! 同目录临时文件，成功后不覆盖地发布。取消在解码、合成、编码和发布边界生效。
mod motion;
mod tiff16;
use image::{codecs::jpeg::JpegEncoder, DynamicImage, ImageDecoder, ImageEncoder, ImageReader};
pub use motion::*;
use pika_domain::*;
use std::{
    io::{BufWriter, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
#[derive(Default, Clone)]
pub struct CancelToken(Arc<AtomicBool>);
impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
    fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Acquire) {
            Err(PikaError::Cancelled)
        } else {
            Ok(())
        }
    }
}
fn decode_err(err: image::ImageError) -> PikaError {
    PikaError::Decode(err.to_string())
}

pub fn export_to_file(
    input: &Path,
    output: &Path,
    spec: &BorderSpec,
    opts: &ExportOptions,
    cancel: &CancelToken,
) -> Result<RenderPlan> {
    export_edited(input, output, spec, &EditState::default(), opts, cancel)
}

fn validate(output: &Path, opts: &ExportOptions, cancel: &CancelToken) -> Result<()> {
    cancel.check()?;
    if opts.version != SCHEMA_VERSION
        || (opts.format == ExportFormat::Jpg && !(1..=100).contains(&opts.jpeg_quality))
    {
        return Err(PikaError::Invalid("版本或 JPG 质量"));
    }
    if opts.color_space == ColorSpace::AdobeRgb && opts.format != ExportFormat::Tiff16 {
        return Err(PikaError::Unsupported("Adobe RGB 仅用于 TIFF"));
    }
    if output.try_exists()? {
        return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
    }
    Ok(())
}

fn read(
    input: &Path,
    edit: &EditState,
    cancel: &CancelToken,
    keep: bool,
) -> Result<(DynamicImage, Option<Vec<u8>>)> {
    cancel.check()?;
    edit.validate()?;
    let mut decoder = ImageReader::open(input)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(decode_err)?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > 50_000_000 || decoder.total_bytes() > 200_000_000 {
        return Err(PikaError::Invalid("源图超出内存上限"));
    }
    let mut exif = if keep {
        decoder.exif_metadata().map_err(decode_err)?
    } else {
        None
    };
    if let Some(chunk) = &mut exif {
        let _ = image::metadata::Orientation::remove_from_exif_chunk(chunk);
    }
    let orientation = decoder.orientation().map_err(decode_err)?;
    let mut src = DynamicImage::from_decoder(decoder).map_err(decode_err)?;
    cancel.check()?;
    if !edit.exif_oriented {
        src.apply_orientation(orientation);
    }
    Ok((pika_render::apply_edit(src, edit)?, exif))
}

pub fn export_edited(
    input: &Path,
    output: &Path,
    spec: &BorderSpec,
    edit: &EditState,
    opts: &ExportOptions,
    cancel: &CancelToken,
) -> Result<RenderPlan> {
    validate(output, opts, cancel)?;
    if opts.format == ExportFormat::Tiff16
        && (spec.kind != BorderType::None
            || spec.caption.enabled
            || !spec.watermark.text.is_empty()
            || matches!(
                spec.style.watermark_style,
                Some(WatermarkStyle::FilmDate | WatermarkStyle::Calendar)
            )
            || spec.style.watermark_png.is_some())
    {
        return Err(PikaError::Unsupported(
            "16-bit TIFF 仅供无框、无信息条和水印的净图",
        ));
    }
    let (src, exif) = read(
        input,
        edit,
        cancel,
        opts.preserve_exif && opts.format != ExportFormat::Tiff16,
    )?;
    if opts.format == ExportFormat::Tiff16 {
        return tiff16::save(src, spec, output, opts, cancel);
    }
    cancel.check()?;
    let (img, plan) = pika_render::render_border(src, spec, opts.target_long_edge)?;
    write(img, output, opts, cancel, exif)?;
    Ok(plan)
}

pub struct Source {
    pub path: std::path::PathBuf,
    pub edit: EditState,
}

pub fn render_collage_to_file(
    inputs: &[Source],
    output: &Path,
    spec: &CollageSpec,
    opts: &ExportOptions,
    cancel: &CancelToken,
) -> Result<CollagePlan> {
    validate(output, opts, cancel)?;
    if opts.format == ExportFormat::Tiff16 {
        return Err(PikaError::Unsupported("拼图不支持 TIFF"));
    }
    let (img, plan) = pika_render::render_collage(inputs.len(), spec, |i| {
        read(&inputs[i].path, &inputs[i].edit, cancel, false).map(|v| v.0)
    })?;
    write(img, output, opts, cancel, None)?;
    Ok(plan)
}

// 固定内置 ICC 模板的创建日期，避免导出时钟改变同一配置的字节。
fn profile_bytes(profile: moxcms::ColorProfile) -> Result<Vec<u8>> {
    let mut bytes = profile
        .encode()
        .map_err(|e| PikaError::Encode(e.to_string()))?;
    // moxcms 0.8 编码时重写日期，ICC 头的 24..36 为六个大端 u16。
    for (slot, value) in bytes[24..36]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip([2026u16, 12, 27, 0, 0, 0])
    {
        slot.copy_from_slice(&value.to_be_bytes());
    }
    Ok(bytes)
}

fn write(
    mut img: image::RgbaImage,
    output: &Path,
    opts: &ExportOptions,
    cancel: &CancelToken,
    exif: Option<Vec<u8>>,
) -> Result<()> {
    cancel.check()?;
    let profile = if opts.color_space == ColorSpace::DisplayP3 {
        let p3 = moxcms::ColorProfile::new_display_p3();
        let err = |e: moxcms::CmsError| PikaError::Encode(e.to_string());
        let trans = moxcms::ColorProfile::new_srgb()
            .create_transform_8bit(
                moxcms::Layout::Rgba,
                &p3,
                moxcms::Layout::Rgba,
                Default::default(),
            )
            .map_err(err)?;
        let mut row = vec![0; img.width() as usize * 4];
        for pixels in img.chunks_exact_mut(row.len()) {
            row.copy_from_slice(pixels);
            trans.transform(&row, pixels).map_err(err)?;
        }
        Some(profile_bytes(p3)?)
    } else {
        None
    };
    let mut tmp = tempfile::NamedTempFile::new_in(output.parent().unwrap_or(Path::new(".")))?;
    {
        let mut writer = BufWriter::new(tmp.as_file_mut());
        match opts.format {
            ExportFormat::Tiff16 => return Err(PikaError::Unsupported("需要净图")),
            ExportFormat::Jpg => {
                let mut rgb = image::RgbImage::new(img.width(), img.height());
                for (p, q) in img.pixels().zip(rgb.pixels_mut()) {
                    let a = u16::from(p[3]);
                    for i in 0..3 {
                        q[i] = ((u16::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8
                    }
                }
                let mut enc = JpegEncoder::new_with_quality(&mut writer, opts.jpeg_quality);
                if let Some(data) = exif {
                    enc.set_exif_metadata(data)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                if let Some(p) = profile {
                    enc.set_icc_profile(p)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                enc.encode_image(&rgb)
            }
            ExportFormat::Png => {
                let mut enc = image::codecs::png::PngEncoder::new(&mut writer);
                if let Some(data) = exif {
                    enc.set_exif_metadata(data)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                if let Some(p) = profile {
                    enc.set_icc_profile(p)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                enc.write_image(
                    &img,
                    img.width(),
                    img.height(),
                    image::ExtendedColorType::Rgba8,
                )
            }
            ExportFormat::Webp => {
                let mut enc = image::codecs::webp::WebPEncoder::new_lossless(&mut writer);
                if let Some(data) = exif {
                    enc.set_exif_metadata(data)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                if let Some(p) = profile {
                    enc.set_icc_profile(p)
                        .map_err(|e| PikaError::Encode(e.to_string()))?;
                }
                enc.write_image(
                    &img,
                    img.width(),
                    img.height(),
                    image::ExtendedColorType::Rgba8,
                )
            }
        }
        .map_err(|e| PikaError::Encode(e.to_string()))?;
        writer.flush()?;
    }
    tmp.as_file().sync_all()?;
    cancel.check()?;
    tmp.persist_noclobber(output).map_err(|e| e.error)?;
    Ok(())
}

pub struct BatchItem {
    pub filename: Option<String>,
    pub sequence: Option<u32>,
    pub id: String,
    pub source: Source,
    pub frame: Option<BorderSpec>,
}
pub struct BatchResult {
    pub id: String,
    pub result: Result<std::path::PathBuf>,
}
fn output_stem(template: Option<&str>, name: &str, date: Option<&str>, index: u32) -> String {
    let template = template
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("{name}-PikaFolio");
    let date: String = date
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .take(8)
        .collect();
    let date = if date.len() == 8 {
        date
    } else {
        pika_domain::today_utc()
    };
    let expanded = template
        .chars()
        .take(256)
        .collect::<String>()
        .replace("{index}", &format!("{index:03}"))
        .replace("{date}", &date)
        .replace("{name}", &name.chars().take(128).collect::<String>());
    let mut out = String::new();
    for ch in expanded.chars() {
        if out.len() + ch.len_utf8() > 200 {
            break;
        }
        out.push(
            if ch.is_control()
                || r#"/\:*?"<>|"#.contains(ch)
                || matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                ch
            },
        );
    }
    let clean = out.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if clean.is_empty() {
        format!("photo-{index:03}")
    } else {
        clean.into()
    }
}
pub fn export_batch(
    items: &[BatchItem],
    dir: &Path,
    global: &BorderSpec,
    opts: &ExportOptions,
    cancel: &CancelToken,
    previous: Option<&[BatchResult]>,
    name_template: Option<String>,
) -> Vec<BatchResult> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            previous.is_none_or(|prior| prior.iter().any(|r| r.id == item.id && r.result.is_err()))
        })
        .map(|(index, item)| {
            let run = || {
                cancel.check()?;
                std::fs::create_dir_all(dir)?;
                let input = &item.source.path;
                let original = item.filename.as_deref().map(Path::new).unwrap_or(input);
                let stem = original
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("photo");
                let date = item.frame.as_ref().unwrap_or(global).style.date.as_deref();
                let stem = output_stem(
                    name_template.as_deref(),
                    stem,
                    date,
                    item.sequence.unwrap_or(index as u32 + 1),
                );
                let ext = match opts.format {
                    ExportFormat::Jpg => "jpg",
                    ExportFormat::Png => "png",
                    ExportFormat::Webp => "webp",
                    ExportFormat::Tiff16 => "tiff",
                };
                for i in 0..10000 {
                    let suffix = if i == 0 {
                        String::new()
                    } else {
                        format!("-{i}")
                    };
                    let dest = dir.join(format!("{stem}{suffix}.{ext}"));
                    match export_edited(
                        input,
                        &dest,
                        item.frame.as_ref().unwrap_or(global),
                        &item.source.edit,
                        opts,
                        cancel,
                    ) {
                        Ok(_) => return Ok(dest),
                        Err(PikaError::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                            continue
                        }
                        Err(e) => return Err(e),
                    }
                }
                Err(PikaError::Invalid("同名文件过多"))
            };
            BatchResult {
                id: item.id.clone(),
                result: run(),
            }
        })
        .collect()
}
pub fn read_photo(input: &Path) -> Result<DynamicImage> {
    Ok(read(input, &EditState::default(), &CancelToken::default(), false)?.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn write_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source.png");
        image::RgbaImage::from_pixel(200, 100, image::Rgba([201, 18, 50, 255]))
            .save(&input)
            .unwrap();
        for (ext, format) in [("jpg", ExportFormat::Jpg), ("png", ExportFormat::Png)] {
            let dest = dir.path().join(format!("copy.{ext}"));
            let spec = BorderSpec {
                kind: BorderType::Solid,
                width_percent: 10.,
                ..Default::default()
            };
            let opts = ExportOptions {
                target_long_edge: 110,
                format,
                ..Default::default()
            };
            let p = export_to_file(&input, &dest, &spec, &opts, &Default::default()).unwrap();
            let img = image::open(&dest).unwrap().into_rgb8();
            assert_eq!(img.dimensions(), (110, 60));
            assert_eq!(p.photo.x, 5);
            assert!(img.get_pixel(55, 30)[0].abs_diff(201) < 4);
            assert!(img.get_pixel(0, 0)[1] > 240);
        }
    }
    #[test]
    fn no_overwrite_or_partial() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.png");
        let dest = dir.path().join("out.png");
        std::fs::write(&path, b"original").unwrap();
        let c = CancelToken::default();
        let run =
            |out: &Path| export_to_file(&path, out, &Default::default(), &Default::default(), &c);
        assert!(matches!(run(&path), Err(PikaError::Io(_))));
        assert!(matches!(run(&dest), Err(PikaError::Decode(_))));
        c.clone().cancel();
        assert!(matches!(run(&dest), Err(PikaError::Cancelled)));
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }

    #[test]
    fn reject_invalid_settings_before_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing");
        let output = dir.path().join("copy.jpg");
        let run = |opts| {
            export_to_file(
                &path,
                &output,
                &Default::default(),
                &opts,
                &Default::default(),
            )
        };
        for jpeg_quality in [0, 101] {
            assert!(matches!(
                run(ExportOptions {
                    jpeg_quality,
                    ..Default::default()
                }),
                Err(PikaError::Invalid(_))
            ));
        }
        assert!(matches!(
            run(ExportOptions {
                color_space: ColorSpace::DisplayP3,
                ..Default::default()
            }),
            Err(PikaError::Io(_))
        ));
        assert!(matches!(run(Default::default()), Err(PikaError::Io(_))));
        assert!(!output.exists());
    }
}
