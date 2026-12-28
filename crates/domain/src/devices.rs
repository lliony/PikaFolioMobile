use super::{PikaError, Result};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub radius: f64,
}
impl ScreenRect {
    pub fn validate(&self) -> Result<()> {
        if self.x >= 0.
            && self.y >= 0.
            && self.w >= 0.02
            && self.h >= 0.02
            && self.x + self.w <= 1.000001
            && self.y + self.h <= 1.000001
            && (0.0..=0.5).contains(&self.radius)
        {
            Ok(())
        } else {
            Err(PikaError::Invalid(
                "屏幕区域越界，宽高至少 2%，圆角不超过 50%",
            ))
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceSelection {
    pub camera_id: String,
    pub finish: Option<String>,
    pub view_mode: String,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeviceStatus {
    Builtin,
    Installed,
    Missing,
}
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceEntry {
    pub camera_id: String,
    pub brand: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub family: String,
    pub asset: String,
    pub finish: Option<String>,
    pub view_mode: String,
    pub view_title: String,
    pub rect: ScreenRect,
    pub status: DeviceStatus,
    pub is_custom: bool,
    pub bytes: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceBody {
    pub png: Arc<[u8]>,
    pub rect: ScreenRect,
    pub phone: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Camera {
    id: String,
    brand: String,
    name: String,
    keywords: Vec<String>,
    family: Option<String>,
    asset: String,
    screen_rect: ScreenRect,
    finish: Option<String>,
    flip_asset: Option<String>,
    flip_screen_rect: Option<ScreenRect>,
    #[serde(default)]
    finishes: Vec<Finish>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Finish {
    finish: String,
    asset: String,
    screen_rect: ScreenRect,
}

fn view_title(finish: Option<&str>, family: Option<&str>) -> String {
    match finish {
        None if family == Some("phone") => "手机",
        None => "相机",
        Some("silver") => "银色",
        Some("black") => "黑色",
        Some("white") => "白色",
        Some("blue") => "蓝色",
        Some("glossBlack") => "亮黑色",
        Some("spaceBlack") => "深空黑",
        Some("midnight") => "午夜色",
        Some("graphite") => "石墨色",
        Some("charcoal") => "炭灰色",
        Some("navy") => "海军蓝",
        Some("violet") => "紫色",
        Some("pink") => "粉色",
        Some("icyBlue") => "冰蓝色",
        Some("ultramarine") => "群青色",
        Some("grayTi") => "钛灰色",
        Some("silverBlueTi") => "钛银蓝",
        Some("naturalTi") => "原色钛金属",
        Some("blackTi") => "钛黑色",
        Some("silverTi") => "钛银色",
        Some(other) => other,
    }
    .into()
}

pub static REGISTRY: LazyLock<Vec<DeviceEntry>> = LazyLock::new(|| {
    let cameras: Vec<Camera> =
        serde_json::from_str(include_str!("../../../assets/devices/cameras.json"))
            .expect("冻结机型注册表");
    let mut rows = vec![];
    for c in cameras {
        let base = DeviceEntry {
            camera_id: c.id,
            status: if c.brand == "PikaFolio" {
                DeviceStatus::Builtin
            } else {
                DeviceStatus::Missing
            },
            brand: c.brand,
            name: c.name,
            keywords: c.keywords,
            asset: c.asset,
            view_title: view_title(c.finish.as_deref(), c.family.as_deref()),
            family: c.family.unwrap_or_else(|| "camera".into()),
            finish: c.finish,
            view_mode: "base".into(),
            rect: c.screen_rect,
            is_custom: false,
            bytes: 0,
        };
        rows.push(base.clone());
        if let (Some(asset), Some(rect)) = (c.flip_asset, c.flip_screen_rect) {
            rows.push(DeviceEntry {
                asset,
                rect,
                view_title: "翻转".into(),
                finish: None,
                view_mode: "top-flip".into(),
                ..base.clone()
            });
        }
        for f in c.finishes {
            rows.push(DeviceEntry {
                asset: f.asset,
                rect: f.screen_rect,
                view_title: view_title(Some(&f.finish), None),
                finish: Some(f.finish),
                view_mode: "finish".into(),
                ..base.clone()
            });
        }
    }
    rows
});
pub fn generic(phone: bool) -> &'static DeviceEntry {
    &REGISTRY[usize::from(phone)]
}
pub fn builtin_png(phone: bool) -> &'static [u8] {
    if phone {
        include_bytes!("../../../assets/devices/pikafolio-phone.png")
    } else {
        include_bytes!("../../../assets/devices/pikafolio-camera.png")
    }
}
fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace('α', "a")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect()
}

pub fn match_device<'a>(
    rows: &'a [DeviceEntry],
    s: &DeviceSelection,
    model: &str,
) -> Option<&'a DeviceEntry> {
    let auto = s.camera_id.is_empty() || s.camera_id == "auto";
    let model = if auto && model.len() <= 1024 {
        normalize(model)
    } else {
        String::new()
    };
    let base = rows.iter().filter(|e| e.view_mode == "base").find(|e| {
        if !auto {
            return e.camera_id == s.camera_id;
        }
        !e.is_custom
            && !model.is_empty()
            && std::iter::once(&e.name).chain(&e.keywords).any(|v| {
                let k = normalize(v);
                model == k || model == normalize(&e.brand) + &k
            })
    })?;
    let mut variants = rows.iter().filter(|e| e.camera_id == base.camera_id);
    Some(
        variants
            .clone()
            .find(|e| e.view_mode == "finish" && e.finish == s.finish)
            .or_else(|| variants.find(|e| s.view_mode == "top-flip" && e.view_mode == "top-flip"))
            .unwrap_or(base),
    )
}

#[test]
fn registry_and_matching() {
    assert_eq!(REGISTRY.len(), 119);
    assert_eq!(
        REGISTRY.iter().filter(|e| e.view_mode == "base").count(),
        73
    );
    for e in REGISTRY.iter() {
        e.rect.validate().unwrap();
    }
    let mut s = DeviceSelection {
        camera_id: "auto".into(),
        view_mode: "top-flip".into(),
        finish: None,
    };
    assert_eq!(
        match_device(&REGISTRY, &s, "SONY ILCE 7CM2").unwrap().asset,
        "sony-a7c2-flip.png"
    );
    assert_eq!(normalize(" α-7 "), "a7");
    s.camera_id = "fujifilm-x100vi".into();
    s.finish = Some("black".into());
    assert_eq!(
        match_device(&REGISTRY, &s, "ILCE-7CM2").unwrap().asset,
        "fujifilm-x100vi-black.png"
    );
}
