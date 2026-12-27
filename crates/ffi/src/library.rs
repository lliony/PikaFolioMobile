use super::*;
use pika_catalog::{Catalog, Filter, Sort};
use std::sync::{Arc, Mutex, MutexGuard};

type Api<T> = Result<T, CoreError>;

#[derive(Clone, uniffi::Record)]
pub struct AssetEdits {
    pub rotation_deg: u16,
    pub crop: NormalizedRect,
    pub rating: u8,
    pub flag: i8,
    pub queued: bool,
    pub exif_oriented: bool,
}
impl From<AssetEdits> for d::EditState {
    fn from(v: AssetEdits) -> Self {
        let NormalizedRect { x, y, w, h } = v.crop;
        Self {
            rotation_deg: v.rotation_deg,
            crop: d::NormalizedRect { x, y, w, h },
            rating: v.rating,
            flag: v.flag,
            queued: v.queued,
            exif_oriented: v.exif_oriented,
        }
    }
}
impl From<d::EditState> for AssetEdits {
    fn from(e: d::EditState) -> Self {
        let d::NormalizedRect { x, y, w, h } = e.crop;
        Self {
            rotation_deg: e.rotation_deg,
            crop: NormalizedRect { x, y, w, h },
            rating: e.rating,
            flag: e.flag,
            queued: e.queued,
            exif_oriented: e.exif_oriented,
        }
    }
}
#[derive(uniffi::Record)]
pub struct LibraryAsset {
    pub id: String,
    pub source_id: String,
    pub filename: String,
    pub taken_at: i64,
    pub edits: AssetEdits,
    pub dhash: Option<i64>,
}
impl From<d::Asset> for LibraryAsset {
    fn from(a: d::Asset) -> Self {
        Self {
            id: a.id.to_string(),
            source_id: a.resource.source_id,
            filename: a.filename,
            taken_at: a.taken_at,
            edits: a.edit.into(),
            dhash: a.dhash,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SavedPreset {
    pub id: i64,
    pub name: String,
    pub spec: String,
}
#[derive(uniffi::Record)]
pub struct Album {
    pub id: i64,
    pub name: String,
}
#[derive(uniffi::Enum)]
pub enum OrderBy {
    Date,
    Name,
    Rating,
}
#[derive(uniffi::Record)]
pub struct SearchFilter {
    pub min_rating: u8,
    pub flag: Option<i8>,
    pub queued: Option<bool>,
    pub format: String,
    pub collection: Option<i64>,
    pub keyword: String,
    pub tags: Vec<i64>,
    pub order: OrderBy,
    pub descending: bool,
    #[uniffi(default = false)]
    pub hide_rejected: bool,
    #[uniffi(default=None)]
    pub camera: Option<String>,
    #[uniffi(default=None)]
    pub lens: Option<String>,
    #[uniffi(default=None)]
    pub media_kind: Option<String>,
}
#[derive(uniffi::Object)]
pub struct CatalogHandle(Mutex<Catalog>);
impl CatalogHandle {
    pub(crate) fn lock(&self) -> Api<MutexGuard<'_, Catalog>> {
        self.0.lock().map_err(|_| CoreError::Io {
            detail: "目录锁异常".into(),
        })
    }
}
fn key(id: &str) -> Api<d::AssetId> {
    id.parse().map_err(|_| CoreError::Invalid {
        detail: "资产 ID".into(),
    })
}

#[uniffi::export]
impl CatalogHandle {
    #[uniffi::constructor]
    pub fn new(path: String) -> Api<Arc<Self>> {
        Ok(Arc::new(Self(Mutex::new(Catalog::open(path)?))))
    }
    pub fn upsert(
        &self,
        source_id: String,
        filename: String,
        taken_at: i64,
        initial: AssetEdits,
    ) -> Api<LibraryAsset> {
        let provider = if source_id.starts_with("content://") {
            d::Provider::AndroidMediastore
        } else if source_id.starts_with("file:") || source_id.starts_with("sample:") {
            d::Provider::SandboxImport
        } else {
            d::Provider::IosPhotokit
        };
        let mut a = d::Asset::new(
            filename,
            taken_at,
            d::Resource {
                provider,
                source_id,
                availability: d::Availability::Ready,
            },
        );
        a.edit = initial.into();
        let c = self.lock()?;
        Ok(c.get(c.upsert(&a)?)?.into())
    }
    pub fn asset(&self, id: String) -> Api<LibraryAsset> {
        Ok(self.lock()?.get(key(&id)?)?.into())
    }
    pub fn search(&self, filter: SearchFilter) -> Api<Vec<LibraryAsset>> {
        let SearchFilter {
            min_rating,
            flag,
            queued,
            format,
            collection,
            keyword,
            tags,
            order,
            descending,
            hide_rejected,
            camera,
            lens,
            media_kind,
        } = filter;
        let sort = match order {
            OrderBy::Date => Sort::TakenAt,
            OrderBy::Name => Sort::Name,
            OrderBy::Rating => Sort::Rating,
        };
        Ok(self
            .lock()?
            .list(&Filter {
                min_rating,
                flag,
                queued,
                format,
                collection,
                keyword,
                tags,
                sort,
                descending,
                hide_rejected,
                camera,
                lens,
                media_kind,
            })?
            .into_iter()
            .map(Into::into)
            .collect())
    }
    pub fn save_edits(&self, id: String, edits: AssetEdits) -> Api<AssetEdits> {
        Ok(self.lock()?.save_edit(key(&id)?, edits.into())?.into())
    }
    pub fn rotate(&self, id: String) -> Api<AssetEdits> {
        Ok(self.lock()?.rotate_cw90(key(&id)?)?.into())
    }
    pub fn set_rating(&self, id: String, rating: u8) -> Api<AssetEdits> {
        Ok(self.lock()?.set_rating(key(&id)?, rating)?.into())
    }
    pub fn set_flag(&self, id: String, flag: i8) -> Api<AssetEdits> {
        Ok(self.lock()?.set_flag(key(&id)?, flag)?.into())
    }
    pub fn toggle_queue(&self, id: String) -> Api<AssetEdits> {
        Ok(self.lock()?.toggle_queue(key(&id)?)?.into())
    }
    pub fn create_tag(&self, name: String) -> Api<i64> {
        Ok(self.lock()?.create_tag(&name)?)
    }
    pub fn tags(&self, asset: Option<String>) -> Api<Vec<Album>> {
        Ok(self
            .lock()?
            .tags(asset.as_deref().map(key).transpose()?)?
            .into_iter()
            .map(|(id, name)| Album { id, name })
            .collect())
    }
    pub fn delete_tag(&self, id: i64) -> Api<()> {
        Ok(self.lock()?.delete_tag(id)?)
    }
    pub fn tag_assets(&self, tag: i64, ids: Vec<String>, include: bool) -> Api<()> {
        let keys = ids.iter().map(|s| key(s)).collect::<Api<Vec<_>>>()?;
        Ok(self.lock()?.tag_assets(tag, &keys, include)?)
    }
    pub fn load_studio_draft(&self) -> Api<Option<String>> {
        Ok(self.lock()?.load_studio_draft()?)
    }
    pub fn save_studio_draft(&self, draft: String) -> Api<()> {
        Ok(self.lock()?.save_studio_draft(&draft)?)
    }
    pub fn clear_studio_draft(&self) -> Api<()> {
        Ok(self.lock()?.clear_studio_draft()?)
    }
    pub fn save_preset(&self, name: String, spec: String) -> Api<i64> {
        Ok(self.lock()?.save_preset(&name, &spec)?)
    }
    pub fn list_presets(&self) -> Api<Vec<SavedPreset>> {
        Ok(self
            .lock()?
            .list_presets()?
            .into_iter()
            .map(|(id, name, spec)| SavedPreset { id, name, spec })
            .collect())
    }
    pub fn delete_preset(&self, id: i64) -> Api<()> {
        Ok(self.lock()?.delete_preset(id)?)
    }
    pub fn create_collection(&self, name: String) -> Api<i64> {
        Ok(self.lock()?.create_collection(&name)?)
    }
    pub fn collections(&self) -> Api<Vec<Album>> {
        Ok(self
            .lock()?
            .collections()?
            .into_iter()
            .map(|(id, name)| Album { id, name })
            .collect())
    }
    pub fn membership(&self, collection: i64, id: String, include: bool) -> Api<()> {
        Ok(self.lock()?.membership(collection, key(&id)?, include)?)
    }
    pub fn preference(&self, name: String) -> Api<Option<String>> {
        Ok(self.lock()?.preference(&name)?)
    }
    pub fn save_preference(&self, name: String, value: String) -> Api<()> {
        Ok(self.lock()?.save_preference(&name, &value)?)
    }
}

#[derive(uniffi::Record)]
pub struct Equipment {
    pub cameras: Vec<String>,
    pub lenses: Vec<String>,
}
#[derive(uniffi::Record)]
pub struct QuickHistory {
    pub id: i64,
    pub direction: String,
    pub peer: String,
    pub filename: String,
    pub bytes: u64,
    pub status: String,
    pub error: Option<String>,
    pub created_at: i64,
}

#[uniffi::export]
impl CatalogHandle {
    pub fn batch_rename(&self, ids: Vec<String>, template: String) -> Api<Vec<String>> {
        let ids = ids.iter().map(|s| key(s)).collect::<Api<Vec<_>>>()?;
        Ok(self.lock()?.batch_rename(&ids, &template)?)
    }
    pub fn list_equipment(&self) -> Api<Equipment> {
        let (cameras, lenses) = self.lock()?.list_equipment()?;
        Ok(Equipment { cameras, lenses })
    }
    pub fn set_metadata(
        &self,
        id: String,
        camera: String,
        lens: String,
        kind: String,
        dhash: Option<i64>,
    ) -> Api<()> {
        Ok(self
            .lock()?
            .set_metadata(key(&id)?, &camera, &lens, &kind, dhash)?)
    }
    pub fn record_quick_transfer(
        &self,
        direction: String,
        peer: String,
        filename: String,
        bytes: u64,
        status: String,
        error: Option<String>,
    ) -> Api<()> {
        Ok(self
            .lock()?
            .record_quick_transfer(&pika_catalog::Transfer {
                id: 0,
                direction,
                peer,
                filename,
                bytes,
                status,
                error,
                created_at: 0,
            })?)
    }
    pub fn list_quick_history(&self) -> Api<Vec<QuickHistory>> {
        Ok(self
            .lock()?
            .list_quick_history()?
            .into_iter()
            .map(|t| QuickHistory {
                id: t.id,
                direction: t.direction,
                peer: t.peer,
                filename: t.filename,
                bytes: t.bytes,
                status: t.status,
                error: t.error,
                created_at: t.created_at,
            })
            .collect())
    }
    pub fn clear_quick_history(&self) -> Api<()> {
        Ok(self.lock()?.clear_quick_history()?)
    }
}

#[uniffi::export]
pub fn media_kind(filename: String) -> String {
    pika_catalog::media_kind(&filename).into()
}

#[uniffi::export]
pub fn compute_dhash(thumbnail: Vec<u8>) -> Api<i64> {
    if thumbnail.len() > 4 << 20 {
        return Err(d::PikaError::Invalid("缩略图过大").into());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(thumbnail))
        .with_guessed_format()
        .map_err(d::PikaError::from)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    Ok(pika_render::dhash(
        &reader
            .decode()
            .map_err(|_| d::PikaError::Invalid("缩略图"))?,
    ))
}

#[derive(uniffi::Record)]
pub struct BurstInput {
    pub id: String,
    pub seconds: i64,
    pub dhash: Option<i64>,
    pub picked: bool,
    pub video: bool,
}
#[derive(uniffi::Record)]
pub struct Burst {
    pub cover: String,
    pub ids: Vec<String>,
}

#[uniffi::export]
pub fn group_bursts(mut assets: Vec<BurstInput>) -> Vec<Burst> {
    assets.retain(|a| !a.video);
    assets.sort_by_key(|a| a.seconds);
    assets
        .chunk_by(|a, b| {
            a.seconds.abs_diff(b.seconds) <= 2
                && a.dhash
                    .zip(b.dhash)
                    .is_some_and(|(x, y)| (x ^ y).count_ones() <= 8)
        })
        .filter(|part| part.len() >= 2)
        .map(|part| Burst {
            cover: part
                .iter()
                .find(|a| a.picked)
                .unwrap_or(&part[0])
                .id
                .clone(),
            ids: part.iter().map(|a| a.id.clone()).collect(),
        })
        .collect()
}

#[test]
fn bursts_chain_and_split() {
    let item = |seconds: i64, dhash| BurstInput {
        id: seconds.to_string(),
        seconds,
        dhash: Some(dhash),
        picked: seconds == 3,
        video: seconds == 2,
    };
    let groups = group_bursts(vec![
        item(5, 65535),
        item(1, 0),
        item(3, 255),
        item(2, -1),
        item(6, 0),
        item(9, 0),
        item(11, 0),
    ]);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].ids, ["1", "3", "5"]);
    assert_eq!(groups[0].cover, "3");
    assert_eq!(groups[1].cover, "9");
}

#[uniffi::export]
impl CatalogHandle {
    pub fn diagnostic_summary(&self) -> Api<String> {
        let db = self.lock()?;
        let (photos, collections, tags) = db.diagnostic_counts()?;
        let mut text=format!("PikaFolio Core {} · {} {}\n图库 {photos} 张 · 合集 {collections} · 标签 {tags}\n最近快传",pika_core_version(),std::env::consts::OS,std::env::consts::ARCH);
        let history = db.list_quick_history()?;
        if history.is_empty() {
            text.push_str(" · 暂无");
        }
        for row in history.iter().take(3) {
            let action = if row.direction == "send" {
                "发送"
            } else {
                "接收"
            };
            let status = match row.status.as_str() {
                "success" => "成功",
                "failed" => "失败",
                _ => "取消",
            };
            text.push_str(&format!("\n{action} · {status}"));
        }
        text.push_str("\n本次运行最近错误");
        if let Ok(errors) = RECENT_ERRORS.lock() {
            if errors.is_empty() {
                text.push_str(" · 暂无");
            }
            for error in errors.iter().rev() {
                text.push_str(&format!("\n{error}"));
            }
        }
        Ok(text)
    }
}
#[test]
fn diagnostics_omit_sensitive_values() {
    let db = CatalogHandle::new(":memory:".into()).unwrap();
    let secret = "token=abc PIN 1244 /private/foo C:\\Users\\bar";
    db.record_quick_transfer(
        "send".into(),
        secret.into(),
        secret.into(),
        1,
        "failed".into(),
        Some(secret.into()),
    )
    .unwrap();
    record_error(&d::PikaError::Decode(secret.into()));
    let report = db.diagnostic_summary().unwrap();
    assert!(
        report.contains("发送 · 失败") && report.contains("解码失败") && report.contains("图库 0")
    );
    for field in secret.split_whitespace() {
        assert!(!report.contains(field));
    }
}
