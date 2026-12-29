//! 绑定只接收本地文件路径，调用方负责沙盒授权和选择新副本路径。
use pika_domain as d;
uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error, thiserror::Error)]
pub enum CoreError {
    #[error("参数无效: {detail}")]
    Invalid { detail: String },
    #[error("尚不支持: {detail}")]
    Unsupported { detail: String },
    #[error("无法读取照片: {detail}")]
    Decode { detail: String },
    #[error("无法编码: {detail}")]
    Encode { detail: String },
    #[error("文件操作失败: {detail}")]
    Io { detail: String },
    #[error("已取消")]
    Cancelled,
}
impl From<d::PikaError> for CoreError {
    fn from(e: d::PikaError) -> Self {
        record_error(&e);
        use d::PikaError::*;
        match e {
            Invalid(s) => Self::Invalid { detail: s.into() },
            Unsupported(s) => Self::Unsupported { detail: s.into() },
            Decode(detail) => Self::Decode { detail },
            Encode(detail) => Self::Encode { detail },
            Cancelled => Self::Cancelled,
            other => Self::Io {
                detail: other.to_string(),
            },
        }
    }
}
#[derive(Clone, Copy, uniffi::Enum)]
pub enum FrameKind {
    None,
    Solid,
    Brand,
    Polaroid,
    Film,
    Poster,
    Floating,
    Torn,
    FilmScan,
    Travel,
    Journey,
    CameraFlip,
    FujiRecipe,
    Popout,
}
#[derive(Clone, uniffi::Record)]
pub struct FrameSpec {
    pub kind: FrameKind,
    pub width_percent: f64,
    /// 按高到低字节排列为 RRGGBBAA。
    pub rgba: u32,
    pub bottom_ratio: f64,
    pub caption_enabled: bool,
}
impl From<FrameSpec> for d::BorderSpec {
    fn from(s: FrameSpec) -> Self {
        use d::BorderType as T;
        let kind = match s.kind {
            FrameKind::None => T::None,
            FrameKind::Solid => T::Solid,
            FrameKind::Brand => T::Brand,
            FrameKind::Polaroid => T::Polaroid,
            FrameKind::Film => T::Film,
            FrameKind::Poster => T::Poster,
            FrameKind::Floating => T::Floating,
            FrameKind::Torn => T::Torn,
            FrameKind::FilmScan => T::FilmScan,
            FrameKind::Travel => T::Travel,
            FrameKind::Journey => T::Journey,
            FrameKind::CameraFlip => T::CameraFlip,
            FrameKind::FujiRecipe => T::FujiRecipe,
            FrameKind::Popout => T::Popout,
        };
        Self {
            kind,
            width_percent: s.width_percent,
            color_rgba: s.rgba.to_be_bytes(),
            bottom_ratio: s.bottom_ratio,
            caption: d::CaptionOptions {
                enabled: s.caption_enabled,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct RectPx {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
impl From<d::PixelRect> for RectPx {
    fn from(r: d::PixelRect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct BorderPlan {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub photo: RectPx,
    pub caption: Option<RectPx>,
    pub margin_px: u32,
    pub bottom_px: u32,
}
impl From<d::RenderPlan> for BorderPlan {
    fn from(p: d::RenderPlan) -> Self {
        Self {
            canvas_width: p.canvas_width,
            canvas_height: p.canvas_height,
            photo: p.photo.into(),
            caption: p.caption.map(Into::into),
            margin_px: p.margin_px,
            bottom_px: p.bottom_px,
        }
    }
}
#[derive(Clone, uniffi::Record)]
pub struct NormalizedRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Clone, uniffi::Enum)]
pub enum FileFormat {
    Jpg,
    Png,
    Webp,
    Tiff16,
}

#[uniffi::export]
pub fn pika_core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[uniffi::export]
pub fn compute_border_plan(
    src_w: u32,
    src_h: u32,
    spec: FrameSpec,
    target_long_edge: u32,
) -> Result<BorderPlan, CoreError> {
    Ok(pika_render::compute_render_plan(src_w, src_h, &spec.into(), target_long_edge)?.into())
}
#[uniffi::export]
pub fn render_border_to_file(
    input_path: String,
    output_path: String,
    spec: FrameSpec,
    target_long_edge: u32,
    format: FileFormat,
    jpeg_quality: u8,
) -> Result<BorderPlan, CoreError> {
    let opts = d::ExportOptions {
        format: match format {
            FileFormat::Jpg => d::ExportFormat::Jpg,
            FileFormat::Png => d::ExportFormat::Png,
            FileFormat::Webp => d::ExportFormat::Webp,
            FileFormat::Tiff16 => d::ExportFormat::Tiff16,
        },
        jpeg_quality,
        target_long_edge,
        ..Default::default()
    };
    Ok(pika_export::export_to_file(
        input_path.as_ref(),
        output_path.as_ref(),
        &spec.into(),
        &opts,
        &Default::default(),
    )?
    .into())
}
#[uniffi::export]
pub fn rotate_crop_cw90(crop: NormalizedRect) -> Result<NormalizedRect, CoreError> {
    let r = d::NormalizedRect {
        x: crop.x,
        y: crop.y,
        w: crop.w,
        h: crop.h,
    };
    r.validate()?;
    let d::NormalizedRect { x, y, w, h } = d::rotate_crop_cw90(r);
    Ok(NormalizedRect { x, y, w, h })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge() {
        assert_eq!(pika_core_version(), "1.0.0");
        let spec = FrameSpec {
            kind: FrameKind::Brand,
            width_percent: 10.,
            rgba: 0xffffffff,
            bottom_ratio: 2.2,
            caption_enabled: true,
        };
        let p = compute_border_plan(150, 100, spec, 0).unwrap();
        assert_eq!((p.canvas_width, p.canvas_height), (170, 130));
        assert_eq!(p.caption.unwrap().h, 10);
        assert!(matches!(
            rotate_crop_cw90(NormalizedRect {
                x: 1.,
                y: 0.,
                w: 1.,
                h: 1.
            }),
            Err(CoreError::Invalid { .. })
        ));
    }
}

mod devices;
pub use devices::*;
mod luts;
pub use luts::*;
mod library;
mod studio;
pub use library::*;
pub use studio::*;
mod quick;
pub use quick::*;
mod usage;
pub use usage::*;

// 仅保留固定类别，不让原始错误、路径或凭据进入诊断缓存。
static RECENT_ERRORS: std::sync::Mutex<std::collections::VecDeque<&'static str>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
fn record_error(error: &d::PikaError) {
    use d::PikaError::*;
    let category = match error {
        Invalid(_) => "参数无效",
        Unsupported(_) => "不支持的格式",
        NotFound => "找不到资产",
        Catalog(_) => "图库错误",
        Decode(_) => "解码失败",
        Encode(_) => "编码失败",
        Io(_) => "文件错误",
        Cancelled => return,
    };
    if let Ok(mut errors) = RECENT_ERRORS.lock() {
        if errors.len() >= 5 {
            errors.pop_front();
        }
        errors.push_back(category);
    }
}
