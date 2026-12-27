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
}
impl From<d::Asset> for LibraryAsset {
    fn from(a: d::Asset) -> Self {
        Self {
            id: a.id.to_string(),
            source_id: a.resource.source_id,
            filename: a.filename,
            taken_at: a.taken_at,
            edits: a.edit.into(),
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
}
#[derive(uniffi::Object)]
pub struct CatalogHandle(Mutex<Catalog>);
impl CatalogHandle {
    fn lock(&self) -> Api<MutexGuard<'_, Catalog>> {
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
