//! 可持久化契约。照片方向和手动旋转分开处理，裁切基于已旋转的显示坐标。
pub mod devices;
use serde::{Deserialize, Serialize};
pub use uuid::Uuid as AssetId;
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum PikaError {
    #[error("参数无效: {0}")]
    Invalid(&'static str),
    #[error("当前版本不支持: {0}")]
    Unsupported(&'static str),
    #[error("找不到资产")]
    NotFound,
    #[error("图库错误: {0}")]
    Catalog(String),
    #[error("解码失败: {0}")]
    Decode(String),
    #[error("编码失败: {0}")]
    Encode(String),
    #[error("文件错误: {0}")]
    Io(#[from] std::io::Error),
    #[error("已取消")]
    Cancelled,
}
pub type Result<T> = std::result::Result<T, PikaError>;

macro_rules! model {
    ($item:item) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        $item
    };
}
macro_rules! choices {
 ($name:ident,$case:literal,$($v:ident),+) => {
 #[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
 #[serde(rename_all=$case)]
 pub enum $name { $($v),+ }
 }
}
choices!(
    Provider,
    "snake_case",
    IosPhotokit,
    AndroidMediastore,
    SandboxImport
);
choices!(
    Availability,
    "snake_case",
    Ready,
    CloudOnly,
    Revoked,
    Missing
);
model!(
    pub struct Resource {
        pub provider: Provider,
        pub source_id: String,
        pub availability: Availability,
    }
);
model!(
    pub struct Asset {
        pub version: u32,
        pub id: AssetId,
        pub filename: String,
        pub taken_at: i64,
        #[serde(default)]
        pub dhash: Option<i64>,
        pub resource: Resource,
        pub edit: EditState,
    }
);
impl Asset {
    pub fn new(filename: String, taken_at: i64, resource: Resource) -> Self {
        Self {
            version: SCHEMA_VERSION,
            id: AssetId::new_v4(),
            filename,
            taken_at,
            dhash: None,
            resource,
            edit: EditState::default(),
        }
    }
}
model!(
    #[derive(Copy)]
    pub struct NormalizedRect {
        pub x: f64,
        pub y: f64,
        pub w: f64,
        pub h: f64,
    }
);
impl Default for NormalizedRect {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            w: 1.,
            h: 1.,
        }
    }
}
impl NormalizedRect {
    pub fn validate(self) -> Result<()> {
        if self.x >= 0.
            && self.y >= 0.
            && self.w > 0.
            && self.h > 0.
            && self.x + self.w <= 1.
            && self.y + self.h <= 1.
        {
            Ok(())
        } else {
            Err(PikaError::Invalid("裁切越界"))
        }
    }
}
pub fn rotate_crop_cw90(r: NormalizedRect) -> NormalizedRect {
    NormalizedRect {
        x: (1. - r.y - r.h).max(0.),
        y: r.x,
        w: r.h,
        h: r.w,
    }
}
model!(
    #[derive(Default)]
    pub struct EditState {
        pub rotation_deg: u16,
        pub exif_oriented: bool,
        pub crop: NormalizedRect,
        pub rating: u8,
        pub flag: i8,
        pub queued: bool,
    }
);
impl EditState {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.rotation_deg, 0 | 90 | 180 | 270)
            || self.rating > 5
            || !(-1..=1).contains(&self.flag)
        {
            return Err(PikaError::Invalid("旋转角度、星级或旗标"));
        }
        self.crop.validate()
    }
}
choices!(
    BorderType,
    "kebab-case",
    None,
    Solid,
    Polaroid,
    Film,
    Poster,
    Floating,
    Torn,
    FilmScan,
    Brand,
    Travel,
    Journey,
    CameraFlip,
    FujiRecipe,
    Popout
);
choices!(
    CollageLayout,
    "kebab-case",
    Auto,
    Grid,
    Masonry,
    Strip,
    Freeform,
    Magazine,
    BackdropStrip
);
choices!(ColorSpace, "kebab-case", Srgb, DisplayP3, AdobeRgb);
choices!(ExportFormat, "lowercase", Jpg, Png, Webp, Tiff16);
model!(
    #[derive(Default)]
    pub struct CaptionOptions {
        pub enabled: bool,
        pub text: String,
    }
);
model!(
    #[derive(Default)]
    pub struct WatermarkOptions {
        pub text: String,
        pub opacity: u8,
        #[serde(default)]
        pub outside: bool,
    }
);
model!(
    pub struct BorderSpec {
        pub version: u32,
        pub kind: BorderType,
        /// 相对源图短边，范围 0..=100。
        pub width_percent: f64,
        pub color_rgba: [u8; 4],
        pub bottom_ratio: f64,
        pub caption: CaptionOptions,
        pub watermark: WatermarkOptions,
        #[serde(default)]
        pub style: FrameStyle,
    }
);
impl Default for BorderSpec {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            kind: BorderType::None,
            width_percent: 8.,
            color_rgba: [255; 4],
            bottom_ratio: 2.2,
            caption: Default::default(),
            watermark: Default::default(),
            style: Default::default(),
        }
    }
}
model!(
    #[derive(Copy)]
    pub struct PixelRect {
        pub x: u32,
        pub y: u32,
        pub w: u32,
        pub h: u32,
    }
);
model!(
    pub struct RenderPlan {
        pub canvas_width: u32,
        pub canvas_height: u32,
        pub photo: PixelRect,
        pub caption: Option<PixelRect>,
        pub margin_px: u32,
        pub bottom_px: u32,
    }
);
model!(
    pub struct ExportOptions {
        pub version: u32,
        pub format: ExportFormat,
        pub color_space: ColorSpace,
        #[serde(default = "preserve_default")]
        pub preserve_exif: bool,
        pub jpeg_quality: u8,
        /// 0 表示不限制，其他值约束含边框画布，不放大。
        pub target_long_edge: u32,
    }
);
fn preserve_default() -> bool {
    true
}
impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            format: ExportFormat::Jpg,
            color_space: ColorSpace::Srgb,
            preserve_exif: true,
            jpeg_quality: 92,
            target_long_edge: 0,
        }
    }
}

model!(
    pub struct CollageSpec {
        pub layout: CollageLayout,
        pub vertical: bool,
        pub long_edge: u32,
        pub margin: u32,
        pub gap: u32,
        pub background: [u8; 4],
        #[serde(default)]
        pub layers: Vec<Layer>,
        #[serde(default)]
        pub aspects: Vec<f64>,
    }
);
model!(
    pub struct CollagePlan {
        pub width: u32,
        pub height: u32,
        pub cells: Vec<PixelRect>,
    }
);
choices!(
    CaptionLayout,
    "kebab-case",
    Classic,
    Split,
    Centered,
    Minimal
);
choices!(
    WatermarkStyle,
    "kebab-case",
    Text,
    FilmDate,
    Pill,
    Stamp,
    Calendar
);
choices!(
    WatermarkPosition,
    "snake_case",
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
    BorderBr
);
fn default_lut_strength() -> f64 {
    100.
}
model!(
    pub struct ColorAdjust {
        #[serde(default)]
        pub lut_path: Option<String>,
        #[serde(default = "default_lut_strength")]
        pub lut_strength: f64,
        #[serde(default)]
        pub exposure: f64,
        #[serde(default)]
        pub contrast: f64,
        #[serde(default)]
        pub highlights: f64,
        #[serde(default)]
        pub shadows: f64,
        #[serde(default)]
        pub temp: f64,
        #[serde(default)]
        pub tint: f64,
        #[serde(default)]
        pub vibrance: f64,
        #[serde(default)]
        pub saturation: f64,
    }
);
impl Default for ColorAdjust {
    fn default() -> Self {
        Self {
            lut_path: None,
            lut_strength: 100.,
            exposure: 0.,
            contrast: 0.,
            highlights: 0.,
            shadows: 0.,
            temp: 0.,
            tint: 0.,
            vibrance: 0.,
            saturation: 0.,
        }
    }
}
impl ColorAdjust {
    pub fn is_identity(&self) -> bool {
        let has_lut = self
            .lut_path
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty())
            && self.lut_strength > 0.001;
        !has_lut
            && self.exposure.abs() < 1e-4
            && self.contrast.abs() < 1e-4
            && self.highlights.abs() < 1e-4
            && self.shadows.abs() < 1e-4
            && self.temp.abs() < 1e-4
            && self.tint.abs() < 1e-4
            && self.vibrance.abs() < 1e-4
            && self.saturation.abs() < 1e-4
    }
    pub fn validate(&self) -> Result<()> {
        let ok_range = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !ok_range(self.lut_strength, 0., 100.)
            || !ok_range(self.exposure, -2.5, 2.5)
            || !ok_range(self.contrast, -100., 100.)
            || !ok_range(self.highlights, -100., 100.)
            || !ok_range(self.shadows, -100., 100.)
            || !ok_range(self.temp, -100., 100.)
            || !ok_range(self.tint, -100., 100.)
            || !ok_range(self.vibrance, -100., 100.)
            || !ok_range(self.saturation, -100., 100.)
        {
            return Err(PikaError::Invalid("调色参数超出范围"));
        }
        Ok(())
    }
}
model!(
    #[derive(Default)]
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
        #[serde(default)]
        pub device: Option<devices::DeviceSelection>,
        #[serde(skip)]
        pub resolved_body: Option<devices::DeviceBody>,
        pub mask_png: Option<String>,
        pub zoom: Option<f64>,
        pub pan_x: f64,
        pub pan_y: f64,
        #[serde(default)]
        pub caption_layout: Option<CaptionLayout>,
        #[serde(default)]
        pub watermark_style: Option<WatermarkStyle>,
        #[serde(default)]
        pub watermark_position: Option<WatermarkPosition>,
        #[serde(default)]
        pub color: ColorAdjust,
    }
);
model!(
    pub struct Layer {
        pub x: f64,
        pub y: f64,
        pub scale: f64,
        pub degrees: f64,
    }
);

/// 未提供拍摄时间时，批量命名和日期水印共用 UTC 日期。
pub fn today_utc() -> String {
    let mut days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let mut year = 1970u64;
    loop {
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        for (m, len) in [
            31,
            28 + u64::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ]
        .into_iter()
        .enumerate()
        {
            if days < len {
                return format!("{year:04}{:02}{:02}", m + 1, days + 1);
            }
            days -= len;
        }
        year += 1;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_roundtrip() {
        let r = NormalizedRect {
            x: 0.125,
            y: 0.25,
            w: 0.5,
            h: 0.625,
        };
        let mut a = rotate_crop_cw90(r);
        assert_eq!(
            a,
            NormalizedRect {
                x: 0.125,
                y: 0.125,
                w: 0.625,
                h: 0.5
            }
        );
        for _ in 0..3 {
            a = rotate_crop_cw90(a)
        }
        assert_eq!(a, r)
    }
    #[test]
    fn reject_invalid() {
        for x in [f64::NAN, -1., 0.1] {
            assert!(NormalizedRect {
                x,
                ..Default::default()
            }
            .validate()
            .is_err())
        }
        assert!(EditState {
            rotation_deg: 45,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
}
