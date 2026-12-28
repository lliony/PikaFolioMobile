use super::*;
use d::devices::{generic, match_device, DeviceBody, REGISTRY};
pub use d::devices::{DeviceEntry, DeviceSelection, DeviceStatus, ScreenRect};
use pika_catalog::devices::DeviceStore;
pub use pika_catalog::devices::{PackExport, PackSummary};
use std::sync::{Arc, Mutex, MutexGuard};

#[uniffi::remote(Record)]
pub struct ScreenRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub radius: f64,
}
#[uniffi::remote(Record)]
pub struct DeviceSelection {
    pub camera_id: String,
    pub finish: Option<String>,
    pub view_mode: String,
}
#[uniffi::remote(Enum)]
pub enum DeviceStatus {
    Builtin,
    Installed,
    Missing,
}
#[uniffi::remote(Record)]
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
#[uniffi::remote(Record)]
pub struct PackSummary {
    pub added: u32,
    pub replaced: u32,
    pub net_bytes: u64,
}
#[uniffi::remote(Record)]
pub struct PackExport {
    pub exported_count: u32,
    pub skipped_custom_count: u32,
}

#[uniffi::export]
pub fn device_registry() -> Vec<DeviceEntry> {
    REGISTRY.clone()
}

#[derive(uniffi::Object)]
pub struct DeviceStoreHandle(Mutex<DeviceStore>);
impl DeviceStoreHandle {
    fn db(&self) -> d::Result<MutexGuard<'_, DeviceStore>> {
        self.0
            .lock()
            .map_err(|_| d::PikaError::Invalid("机身库不可用"))
    }
}
#[uniffi::export]
impl DeviceStoreHandle {
    #[uniffi::constructor]
    pub fn new(path: String) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self(Mutex::new(DeviceStore::open(path)?))))
    }
    pub fn list_devices(&self) -> Result<Vec<DeviceEntry>, CoreError> {
        Ok(self.db()?.list()?)
    }
    pub fn resolve_device(
        &self,
        selection: DeviceSelection,
        model: String,
    ) -> Result<DeviceEntry, CoreError> {
        Ok(match_device(&self.db()?.list()?, &selection, &model)
            .unwrap_or_else(|| generic(false))
            .clone())
    }
    pub fn compute_device_plan(
        &self,
        src_w: u32,
        src_h: u32,
        spec: FrameSpec,
        target_long_edge: u32,
        selection: DeviceSelection,
        model: String,
    ) -> Result<BorderPlan, CoreError> {
        let mut spec: d::BorderSpec = spec.into();
        spec.style.device = Some(selection);
        DeviceCache::default().resolve(&mut spec.style, &model, Some(self))?;
        Ok(pika_render::compute_render_plan(src_w, src_h, &spec, target_long_edge)?.into())
    }
    pub fn inspect_pikabodies(&self, path: String) -> Result<PackSummary, CoreError> {
        Ok(self.db()?.inspect_pikabodies(path.as_ref())?)
    }
    pub fn import_pikabodies(&self, path: String) -> Result<PackSummary, CoreError> {
        Ok(self.db()?.import_pikabodies(path.as_ref())?)
    }
    pub fn import_device_png(
        &self,
        asset: String,
        rect: ScreenRect,
        png: Vec<u8>,
        custom_name: Option<String>,
        family: String,
    ) -> Result<String, CoreError> {
        Ok(self.db()?.import_device_png(
            &asset,
            rect,
            &png,
            custom_name.as_deref().map(|s| (s, family.as_str())),
        )?)
    }
    pub fn remove_device_body(&self, asset: String) -> Result<(), CoreError> {
        Ok(self.db()?.remove_device_body(&asset)?)
    }
    pub fn read_device_png(&self, asset: String) -> Result<Vec<u8>, CoreError> {
        Ok(self.db()?.read_device_png(&asset)?)
    }
    pub fn export_pikabodies(&self, path: String) -> Result<PackExport, CoreError> {
        let dest = std::path::Path::new(&path);
        let dir = dest.parent().ok_or(d::PikaError::Invalid("缺少导出目录"))?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(d::PikaError::from)?;
        let result = self.db()?.export_pikabodies(tmp.as_file_mut())?;
        tmp.persist_noclobber(dest)
            .map_err(|e| d::PikaError::Io(e.error))?;
        Ok(result)
    }
}

// 同一批次共享机身字节，避免每张照片重复保留大 PNG。
#[derive(Default)]
pub(crate) struct DeviceCache {
    rows: Option<Vec<DeviceEntry>>,
    bodies: std::collections::HashMap<String, DeviceBody>,
}
impl DeviceCache {
    pub fn resolve(
        &mut self,
        style: &mut d::FrameStyle,
        model: &str,
        store: Option<&DeviceStoreHandle>,
    ) -> d::Result<()> {
        let Some(selection) = style.device.as_ref() else {
            return Ok(());
        };
        if self.rows.is_none() {
            self.rows = Some(match store {
                Some(s) => s.db()?.list()?,
                None => device_registry(),
            })
        }
        let Some(entry) = match_device(self.rows.as_deref().unwrap(), selection, model) else {
            return Ok(());
        };
        style.phone = entry.family == "phone";
        if entry.status == DeviceStatus::Installed {
            if let Some(db) = store {
                if !self.bodies.contains_key(&entry.asset) {
                    let png = db.db()?.read_device_png(&entry.asset)?.into();
                    self.bodies.insert(
                        entry.asset.clone(),
                        DeviceBody {
                            png,
                            rect: entry.rect,
                            phone: style.phone,
                        },
                    );
                }
                style.resolved_body = self.bodies.get(&entry.asset).cloned();
            }
        }
        Ok(())
    }
}

#[test]
fn missing_phone_falls_back_and_custom_resolves() {
    let store = DeviceStoreHandle::new(":memory:".into()).unwrap();
    let phone = REGISTRY
        .iter()
        .find(|r| r.family == "phone" && r.status == DeviceStatus::Missing)
        .unwrap();
    let mut style = d::FrameStyle {
        device: Some(DeviceSelection {
            camera_id: "auto".into(),
            finish: None,
            view_mode: "base".into(),
        }),
        ..Default::default()
    };
    DeviceCache::default()
        .resolve(&mut style, &phone.name, Some(&store))
        .unwrap();
    assert!(style.phone && style.resolved_body.is_none());
    let id = store
        .import_device_png(
            String::new(),
            phone.rect,
            d::devices::builtin_png(true).to_vec(),
            Some("私有".into()),
            "phone".into(),
        )
        .unwrap();
    style.device.as_mut().unwrap().camera_id = id;
    DeviceCache::default()
        .resolve(&mut style, "", Some(&store))
        .unwrap();
    assert!(style.resolved_body.unwrap().phone);
}
