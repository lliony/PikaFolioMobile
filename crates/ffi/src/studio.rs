use super::*;
use pika_export as ex;
use std::sync::Arc;

#[derive(uniffi::Object, Default)]
pub struct ExportToken(ex::CancelToken);
#[uniffi::export]
impl ExportToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    pub fn cancel(&self) {
        self.0.cancel()
    }
}

#[derive(Clone, uniffi::Record)]
pub struct PhotoSource {
    pub path: String,
    pub edits: AssetEdits,
}
impl From<PhotoSource> for ex::Source {
    fn from(s: PhotoSource) -> Self {
        Self {
            path: s.path.into(),
            edit: s.edits.into(),
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct FrameJob {
    pub id: String,
    pub source: PhotoSource,
    pub frame: Option<FrameSpec>,
    pub caption: String,
    pub watermark: String,
    pub outside: bool,
    #[uniffi(default=None)]
    pub style: Option<FrameStyle>,
    #[uniffi(default=None)]
    pub filename: Option<String>,
    #[uniffi(default=None)]
    pub sequence: Option<u32>,
}
#[derive(Clone, uniffi::Record)]
pub struct OutputSpec {
    pub format: FileFormat,
    pub jpeg_quality: u8,
    pub long_edge: u32,
    #[uniffi(default = false)]
    pub display_p3: bool,
    #[uniffi(default = true)]
    pub preserve_exif: bool,
    #[uniffi(default = false)]
    pub adobe_rgb: bool,
}
impl From<OutputSpec> for d::ExportOptions {
    fn from(s: OutputSpec) -> Self {
        Self {
            format: match s.format {
                FileFormat::Jpg => d::ExportFormat::Jpg,
                FileFormat::Png => d::ExportFormat::Png,
                FileFormat::Webp => d::ExportFormat::Webp,
                FileFormat::Tiff16 => d::ExportFormat::Tiff16,
            },
            jpeg_quality: s.jpeg_quality,
            target_long_edge: s.long_edge,
            preserve_exif: s.preserve_exif,
            color_space: if s.adobe_rgb {
                d::ColorSpace::AdobeRgb
            } else if s.display_p3 {
                d::ColorSpace::DisplayP3
            } else {
                d::ColorSpace::Srgb
            },
            ..Default::default()
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct ExportResult {
    pub id: String,
    pub output_path: Option<String>,
    pub failure: Option<String>,
}
#[allow(clippy::too_many_arguments)]
#[uniffi::export(default(name_template = None, device_store=None))]
pub fn export_batch(
    jobs: Vec<FrameJob>,
    directory: String,
    global: FrameSpec,
    output: OutputSpec,
    previous: Option<Vec<ExportResult>>,
    token: Arc<ExportToken>,
    name_template: Option<String>,
    device_store: Option<Arc<DeviceStoreHandle>>,
) -> Result<Vec<ExportResult>, CoreError> {
    if matches!(output.format, FileFormat::Tiff16)
        && jobs.iter().any(|j| {
            let f = j.frame.as_ref().unwrap_or(&global);
            !matches!(f.kind, FrameKind::None)
                || f.caption_enabled
                || !j.watermark.is_empty()
                || j.style.as_ref().is_some_and(|s| {
                    s.watermark_png.is_some()
                        || matches!(
                            s.watermark_style,
                            Some(WatermarkStyle::FilmDate | WatermarkStyle::Calendar)
                        )
                        || !d::FrameStyle::from(s.clone()).color.is_identity()
                })
        })
    {
        return Err(d::PikaError::Unsupported(
            "16-bit TIFF 仅供无框、无调色、无信息条和水印的净图",
        )
        .into());
    }
    let mut ids = std::collections::HashSet::new();
    if jobs.iter().any(|j| j.id.is_empty() || !ids.insert(&j.id)) {
        return Err(d::PikaError::Invalid("任务 ID 为空或重复").into());
    }
    let mut cache = devices::DeviceCache::default();
    let items: Vec<_> = jobs
        .into_iter()
        .enumerate()
        .filter(|(_, j)| {
            previous
                .as_ref()
                .is_none_or(|rows| rows.iter().any(|r| r.id == j.id && r.failure.is_some()))
        })
        .map(|(index, mut j)| {
            let mut frame: d::BorderSpec = j.frame.unwrap_or_else(|| global.clone()).into();
            frame.caption.text = j.caption;
            let model = j
                .style
                .as_mut()
                .and_then(|s| s.camera_model.take())
                .unwrap_or_default();
            frame.style = j.style.map(Into::into).unwrap_or_default();
            frame.watermark = d::WatermarkOptions {
                text: j.watermark,
                outside: j.outside,
                opacity: 230,
            };
            if frame.kind == d::BorderType::CameraFlip {
                cache.resolve(&mut frame.style, &model, device_store.as_deref())?;
            }
            Ok(ex::BatchItem {
                id: j.id,
                filename: j.filename,
                sequence: Some(j.sequence.unwrap_or(index as u32 + 1)),
                source: j.source.into(),
                frame: Some(frame),
            })
        })
        .collect::<d::Result<_>>()?;
    Ok(ex::export_batch(
        &items,
        directory.as_ref(),
        &global.into(),
        &output.into(),
        &token.0,
        None,
        name_template,
    )
    .into_iter()
    .map(|r| {
        let (output_path, failure) = match r.result {
            Ok(p) => (Some(p.to_string_lossy().into_owned()), None),
            Err(e) => {
                super::record_error(&e);
                (None, Some(e.to_string()))
            }
        };
        ExportResult {
            id: r.id,
            output_path,
            failure,
        }
    })
    .collect())
}
#[derive(Clone, uniffi::Enum)]
pub enum CollageKind {
    Grid,
    Horizontal,
    Vertical,
    Auto,
    Masonry,
    Magazine,
    Freeform,
    BackdropStrip,
}
#[derive(Clone, uniffi::Record)]
pub struct CollageSpec {
    pub kind: CollageKind,
    pub long_edge: u32,
    pub margin: u32,
    pub gap: u32,
    pub rgba: u32,
    #[uniffi(default = false)]
    pub display_p3: bool,
    #[uniffi(default=None)]
    pub layers: Option<Vec<Layer>>,
    #[uniffi(default=None)]
    pub aspects: Option<Vec<f64>>,
}
impl From<CollageSpec> for d::CollageSpec {
    fn from(s: CollageSpec) -> Self {
        Self {
            layout: match s.kind {
                CollageKind::Auto => d::CollageLayout::Auto,
                CollageKind::Masonry => d::CollageLayout::Masonry,
                CollageKind::Magazine => d::CollageLayout::Magazine,
                CollageKind::Freeform => d::CollageLayout::Freeform,
                CollageKind::BackdropStrip => d::CollageLayout::BackdropStrip,
                CollageKind::Grid => d::CollageLayout::Grid,
                _ => d::CollageLayout::Strip,
            },
            layers: s
                .layers
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            aspects: s.aspects.unwrap_or_default(),
            vertical: matches!(s.kind, CollageKind::Vertical),
            long_edge: s.long_edge,
            margin: s.margin,
            gap: s.gap,
            background: s.rgba.to_be_bytes(),
        }
    }
}
#[derive(uniffi::Record)]
pub struct CollagePlan {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<RectPx>,
}
impl From<d::CollagePlan> for CollagePlan {
    fn from(p: d::CollagePlan) -> Self {
        Self {
            width: p.width,
            height: p.height,
            cells: p.cells.into_iter().map(Into::into).collect(),
        }
    }
}
#[uniffi::export]
pub fn compute_collage_plan(count: u32, spec: CollageSpec) -> Result<CollagePlan, CoreError> {
    Ok(pika_render::compute_collage_plan(count as usize, &spec.into())?.into())
}
#[uniffi::export]
pub fn render_collage_to_file(
    sources: Vec<PhotoSource>,
    output_path: String,
    spec: CollageSpec,
    format: FileFormat,
    jpeg_quality: u8,
    token: Arc<ExportToken>,
) -> Result<CollagePlan, CoreError> {
    let opts = OutputSpec {
        format,
        jpeg_quality,
        long_edge: spec.long_edge,
        display_p3: spec.display_p3,
        preserve_exif: false,
        adobe_rgb: false,
    };
    Ok(ex::render_collage_to_file(
        &sources.into_iter().map(Into::into).collect::<Vec<_>>(),
        output_path.as_ref(),
        &spec.into(),
        &opts.into(),
        &token.0,
    )?
    .into())
}
#[derive(Clone, Copy, uniffi::Enum)]
pub enum CaptionLayout {
    Classic,
    Split,
    Centered,
    Minimal,
}
impl From<CaptionLayout> for d::CaptionLayout {
    fn from(value: CaptionLayout) -> Self {
        match value {
            CaptionLayout::Classic => Self::Classic,
            CaptionLayout::Split => Self::Split,
            CaptionLayout::Centered => Self::Centered,
            CaptionLayout::Minimal => Self::Minimal,
        }
    }
}
#[derive(Clone, Copy, uniffi::Enum)]
pub enum WatermarkStyle {
    Text,
    FilmDate,
    Pill,
    Stamp,
    Calendar,
}
impl From<WatermarkStyle> for d::WatermarkStyle {
    fn from(value: WatermarkStyle) -> Self {
        match value {
            WatermarkStyle::Text => Self::Text,
            WatermarkStyle::FilmDate => Self::FilmDate,
            WatermarkStyle::Pill => Self::Pill,
            WatermarkStyle::Stamp => Self::Stamp,
            WatermarkStyle::Calendar => Self::Calendar,
        }
    }
}
#[derive(Clone, Copy, uniffi::Enum)]
pub enum WatermarkPosition {
    Tl,
    Tc,
    Tr,
    Ml,
    Mc,
    Mr,
    Bl,
    Bc,
    Br,
    BorderTl,
    BorderTc,
    BorderTr,
    BorderBl,
    BorderBc,
    BorderBr,
}
impl From<WatermarkPosition> for d::WatermarkPosition {
    fn from(value: WatermarkPosition) -> Self {
        match value {
            WatermarkPosition::Tl => Self::Tl,
            WatermarkPosition::Tc => Self::Tc,
            WatermarkPosition::Tr => Self::Tr,
            WatermarkPosition::Ml => Self::Ml,
            WatermarkPosition::Mc => Self::Mc,
            WatermarkPosition::Mr => Self::Mr,
            WatermarkPosition::Bl => Self::Bl,
            WatermarkPosition::Bc => Self::Bc,
            WatermarkPosition::Br => Self::Br,
            WatermarkPosition::BorderTl => Self::BorderTl,
            WatermarkPosition::BorderTc => Self::BorderTc,
            WatermarkPosition::BorderTr => Self::BorderTr,
            WatermarkPosition::BorderBl => Self::BorderBl,
            WatermarkPosition::BorderBc => Self::BorderBc,
            WatermarkPosition::BorderBr => Self::BorderBr,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct FrameStyle {
    pub brand: Option<String>,
    pub font_path: Option<String>,
    pub watermark_png: Option<String>,
    pub watermark_left: bool,
    pub date: Option<String>,
    pub recipe: Option<String>,
    pub parameters: Option<String>,
    pub film120: bool,
    pub phone: bool,
    pub body_png: Option<String>,
    pub mask_png: Option<String>,
    pub zoom: Option<f64>,
    pub pan_x: f64,
    pub pan_y: f64,
    #[uniffi(default=None)]
    pub caption_layout: Option<CaptionLayout>,
    #[uniffi(default=None)]
    pub watermark_style: Option<WatermarkStyle>,
    #[uniffi(default=None)]
    pub watermark_position: Option<WatermarkPosition>,
    #[uniffi(default=None)]
    pub device: Option<DeviceSelection>,
    #[uniffi(default=None)]
    pub camera_model: Option<String>,
    #[uniffi(default=None)]
    pub lut_path: Option<String>,
    #[uniffi(default = 100.0)]
    pub lut_strength: f64,
    #[uniffi(default = 0.0)]
    pub exposure: f64,
    #[uniffi(default = 0.0)]
    pub contrast: f64,
    #[uniffi(default = 0.0)]
    pub highlights: f64,
    #[uniffi(default = 0.0)]
    pub shadows: f64,
    #[uniffi(default = 0.0)]
    pub temp: f64,
    #[uniffi(default = 0.0)]
    pub tint: f64,
    #[uniffi(default = 0.0)]
    pub vibrance: f64,
    #[uniffi(default = 0.0)]
    pub saturation: f64,
}
impl From<FrameStyle> for d::FrameStyle {
    fn from(v: FrameStyle) -> Self {
        Self {
            brand: v.brand,
            font_path: v.font_path,
            watermark_png: v.watermark_png,
            watermark_left: v.watermark_left,
            date: v.date,
            recipe: v.recipe,
            parameters: v.parameters,
            film120: v.film120,
            phone: v.phone,
            body_png: v.body_png,
            device: v.device,
            resolved_body: None,
            mask_png: v.mask_png,
            zoom: v.zoom,
            pan_x: v.pan_x,
            pan_y: v.pan_y,
            caption_layout: v.caption_layout.map(Into::into),
            watermark_style: v.watermark_style.map(Into::into),
            watermark_position: v.watermark_position.map(Into::into),
            color: d::ColorAdjust {
                lut_path: v.lut_path,
                lut_strength: v.lut_strength,
                exposure: v.exposure,
                contrast: v.contrast,
                highlights: v.highlights,
                shadows: v.shadows,
                temp: v.temp,
                tint: v.tint,
                vibrance: v.vibrance,
                saturation: v.saturation,
            },
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct Layer {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub degrees: f64,
}
impl From<Layer> for d::Layer {
    fn from(v: Layer) -> Self {
        Self {
            x: v.x,
            y: v.y,
            scale: v.scale,
            degrees: v.degrees,
        }
    }
}
#[uniffi::export]
pub fn validate_body_png(path: String) -> Result<(), CoreError> {
    pika_render::load_body_png(&path)?;
    Ok(())
}
#[uniffi::export]
pub fn validate_watermark(path: String) -> Result<(), CoreError> {
    pika_render::load_png(&path)?;
    Ok(())
}
#[derive(uniffi::Record)]
pub struct MotionInfo {
    pub video_length: u64,
    pub presentation_timestamp_us: i64,
}
#[uniffi::export]
pub fn pack_motion_photo(
    jpeg_path: String,
    mp4_path: String,
    output_path: String,
    presentation_timestamp_us: i64,
) -> Result<(), CoreError> {
    Ok(ex::pack_motion_photo(
        jpeg_path.as_ref(),
        mp4_path.as_ref(),
        output_path.as_ref(),
        presentation_timestamp_us,
    )?)
}
#[uniffi::export]
pub fn inspect_motion_photo(path: String) -> Result<MotionInfo, CoreError> {
    let (video_length, presentation_timestamp_us) = ex::inspect_motion_photo(path.as_ref())?;
    Ok(MotionInfo {
        video_length,
        presentation_timestamp_us,
    })
}
#[uniffi::export]
pub fn tag_live_photo_still(
    jpeg_path: String,
    output_path: String,
    asset_identifier: String,
) -> Result<(), CoreError> {
    Ok(ex::tag_live_photo_still(
        jpeg_path.as_ref(),
        output_path.as_ref(),
        &asset_identifier,
    )?)
}
