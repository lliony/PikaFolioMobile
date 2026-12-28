//! 编辑是独立文档。系统来源重新入库只刷新资源信息，不覆盖已有编辑。
pub mod devices;
use pika_domain::*;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;

mod extras;
pub use extras::*;
const CATALOG_VERSION: u32 = 3;
pub struct Catalog(Connection);
#[derive(Default, Clone, Copy)]
pub enum Sort {
    #[default]
    TakenAt,
    Name,
    Rating,
}
#[derive(Default)]
pub struct Filter {
    pub min_rating: u8,
    pub flag: Option<i8>,
    pub queued: Option<bool>,
    pub sort: Sort,
    pub descending: bool,
    pub collection: Option<i64>,
    pub format: String,
    pub keyword: String,
    pub tags: Vec<i64>,
    pub hide_rejected: bool,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub media_kind: Option<String>,
}
fn db(err: impl std::fmt::Display) -> PikaError {
    PikaError::Catalog(err.to_string())
}
const SELECT: &str = "SELECT id,filename,taken_at,resource,edit,dhash FROM assets";
fn decode(row: &rusqlite::Row<'_>) -> Result<Asset> {
    let text = |i: usize| row.get::<_, String>(i).map_err(db);
    let asset = Asset {
        version: SCHEMA_VERSION,
        id: text(0)?.parse().map_err(db)?,
        filename: text(1)?,
        dhash: row.get(5).map_err(db)?,
        taken_at: row.get(2).map_err(db)?,
        resource: serde_json::from_str(&text(3)?).map_err(db)?,
        edit: serde_json::from_str(&text(4)?).map_err(db)?,
    };
    asset.edit.validate()?;
    Ok(asset)
}
impl Catalog {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path).map_err(db)?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; BEGIN IMMEDIATE;").map_err(db)?;
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db)?;
        if version > CATALOG_VERSION {
            return Err(PikaError::Unsupported("图库版本"));
        }
        conn.execute_batch("CREATE TABLE IF NOT EXISTS preferences(key TEXT PRIMARY KEY,value TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS assets(
 id TEXT PRIMARY KEY NOT NULL,filename TEXT NOT NULL,taken_at INTEGER NOT NULL,
 resource TEXT NOT NULL CHECK(json_valid(resource)),
 edit TEXT NOT NULL CHECK(json_valid(edit)),
 rating INTEGER GENERATED ALWAYS AS (json_extract(edit,'$.rating')) CHECK(rating BETWEEN 0 AND 5),
 flag INTEGER GENERATED ALWAYS AS (json_extract(edit,'$.flag')) CHECK(flag BETWEEN -1 AND 1),
 queued INTEGER GENERATED ALWAYS AS (json_extract(edit,'$.queued')) CHECK(queued IN (0,1)));
 CREATE UNIQUE INDEX IF NOT EXISTS by_source ON assets(json_extract(resource,'$.provider'),json_extract(resource,'$.source_id'));
 CREATE INDEX IF NOT EXISTS by_date ON assets(taken_at);
 CREATE TABLE IF NOT EXISTS collections(id INTEGER PRIMARY KEY,name TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS collection_items(collection_id INTEGER NOT NULL REFERENCES collections ON DELETE CASCADE,asset_id TEXT NOT NULL REFERENCES assets ON DELETE CASCADE, PRIMARY KEY(collection_id,asset_id));
 CREATE TABLE IF NOT EXISTS tags(id INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE,color TEXT);
 CREATE TABLE IF NOT EXISTS asset_tags(asset_id TEXT NOT NULL REFERENCES assets ON DELETE CASCADE,tag_id INTEGER NOT NULL REFERENCES tags ON DELETE CASCADE,PRIMARY KEY(asset_id,tag_id));
 CREATE TABLE IF NOT EXISTS border_presets(id INTEGER PRIMARY KEY,name TEXT NOT NULL,spec TEXT NOT NULL CHECK(json_valid(spec)));
 CREATE TABLE IF NOT EXISTS quick_history(
 id INTEGER PRIMARY KEY AUTOINCREMENT,direction TEXT NOT NULL CHECK(direction IN ('send','receive')),
 peer TEXT NOT NULL,filename TEXT NOT NULL,bytes INTEGER NOT NULL CHECK(bytes>=0),
 status TEXT NOT NULL CHECK(status IN ('success','failed','cancelled')),error TEXT,created_at INTEGER NOT NULL DEFAULT(unixepoch()));
 CREATE TRIGGER IF NOT EXISTS keep_recent AFTER INSERT ON quick_history BEGIN
 DELETE FROM quick_history WHERE id NOT IN (SELECT id FROM quick_history ORDER BY id DESC LIMIT 30); END;").map_err(db)?;
        if version < 2 {
            conn.execute_batch(
                "ALTER TABLE assets ADD COLUMN dhash INTEGER;
             ALTER TABLE assets ADD COLUMN camera TEXT;
             ALTER TABLE assets ADD COLUMN lens TEXT;
             ALTER TABLE assets ADD COLUMN media_kind TEXT;
             ALTER TABLE assets ADD COLUMN renamed INTEGER NOT NULL DEFAULT 0;",
            )
            .map_err(db)?;
            let mut rows = conn.prepare("SELECT id,filename FROM assets").map_err(db)?;
            let mut update = conn
                .prepare("UPDATE assets SET media_kind=? WHERE id=?")
                .map_err(db)?;
            let mut cursor = rows.query([]).map_err(db)?;
            while let Some(row) = cursor.next().map_err(db)? {
                let filename: String = row.get(1).map_err(db)?;
                update
                    .execute(params![
                        media_kind(&filename),
                        row.get::<_, String>(0).map_err(db)?
                    ])
                    .map_err(db)?;
            }
        }
        if version < 3 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS studio_draft(
                id INTEGER PRIMARY KEY CHECK(id=1),
                draft TEXT NOT NULL CHECK(json_valid(draft) AND json_type(draft)='object'));",
            )
            .map_err(db)?;
        }
        conn.pragma_update(None, "user_version", CATALOG_VERSION)
            .map_err(db)?;
        conn.execute_batch("COMMIT;").map_err(db)?;
        Ok(Self(conn))
    }
    pub fn load_studio_draft(&self) -> Result<Option<String>> {
        self.0
            .query_row("SELECT draft FROM studio_draft WHERE id=1", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db)
    }
    pub fn save_studio_draft(&self, draft: &str) -> Result<()> {
        self.0.execute("INSERT INTO studio_draft(id,draft) VALUES(1,?) ON CONFLICT(id) DO UPDATE SET draft=excluded.draft",[draft]).map_err(db)?;
        Ok(())
    }
    pub fn clear_studio_draft(&self) -> Result<()> {
        self.0.execute("DELETE FROM studio_draft", []).map_err(db)?;
        Ok(())
    }
    /// 返回实际稳定 ID。拒绝用同一个 ID 绑定不同来源。
    pub fn upsert(&self, a: &Asset) -> Result<AssetId> {
        if a.version != SCHEMA_VERSION || a.resource.source_id.is_empty() {
            return Err(PikaError::Invalid("资产版本或来源"));
        }
        a.edit.validate()?;
        let id:String=self.0.query_row("INSERT INTO assets(id,filename,taken_at,resource,edit,dhash,media_kind) VALUES(?1,?2,?3,?4,?5,?6,?7)
 ON CONFLICT(json_extract(resource,'$.provider'),json_extract(resource,'$.source_id'))
 DO UPDATE SET filename=CASE WHEN renamed OR json_extract(resource,'$.source_id') LIKE 'file:%' THEN filename ELSE excluded.filename END,dhash=coalesce(excluded.dhash,dhash),taken_at=excluded.taken_at,resource=excluded.resource RETURNING id",
 params![a.id.to_string(),a.filename,a.taken_at,serde_json::to_string(&a.resource).map_err(db)?,serde_json::to_string(&a.edit).map_err(db)?,a.dhash,media_kind(&a.filename)],|r|r.get(0)).map_err(db)?;
        id.parse().map_err(db)
    }
    pub fn get(&self, id: AssetId) -> Result<Asset> {
        self.0
            .query_row(&format!("{SELECT} WHERE id=?"), [id.to_string()], |r| {
                Ok(decode(r))
            })
            .optional()
            .map_err(db)?
            .ok_or(PikaError::NotFound)?
    }
    pub fn list(&self, f: &Filter) -> Result<Vec<Asset>> {
        let sort = match f.sort {
            Sort::Name => "filename COLLATE NOCASE",
            Sort::Rating => "rating",
            Sort::TakenAt => "taken_at",
        };
        let order = if f.descending { "DESC" } else { "ASC" };
        let mut stmt=self.0.prepare(&format!("{SELECT} WHERE rating>=?1 AND (?2 IS NULL OR flag=?2) AND (?3 IS NULL OR queued=?3)
 AND (?4 IS NULL OR EXISTS (SELECT 1 FROM collection_items WHERE asset_id=assets.id AND collection_id=?4))
 AND (?5='' OR lower(substr(filename,-length(?5)-1))='.'||lower(?5)
 OR (lower(?5) IN ('jpg','jpeg') AND (lower(filename) LIKE '%.jpeg' OR lower(filename) LIKE '%.jpg')))
 AND NOT EXISTS (SELECT 1 FROM json_each(?7) t WHERE NOT EXISTS
 (SELECT 1 FROM asset_tags WHERE asset_id=assets.id AND tag_id=t.value))
 AND (NOT ?8 OR flag<>-1) AND (?9 IS NULL OR camera=?9) AND (?10 IS NULL OR lens=?10)
 AND (?11 IS NULL OR ?11='all' OR media_kind=?11)
 AND instr(lower(filename),lower(?6))>0 ORDER BY {sort} {order},id")).map_err(db)?;
        let mut rows = stmt
            .query(params![
                f.min_rating,
                f.flag,
                f.queued,
                f.collection,
                f.format.trim().trim_start_matches('.'),
                f.keyword.trim(),
                serde_json::to_string(&f.tags).map_err(db)?,
                f.hide_rejected,
                f.camera,
                f.lens,
                f.media_kind
            ])
            .map_err(db)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next().map_err(db)? {
            out.push(decode(r)?)
        }
        Ok(out)
    }
    pub fn create_tag(&self, name: &str) -> Result<i64> {
        if name.trim().is_empty() {
            return Err(PikaError::Invalid("标签名称"));
        }
        self.0
            .execute("INSERT INTO tags(name) VALUES(?)", [name.trim()])
            .map_err(db)?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn tags(&self, asset: Option<AssetId>) -> Result<Vec<(i64, String)>> {
        let mut stmt=self.0.prepare("SELECT id,name FROM tags WHERE ?1 IS NULL OR id IN (SELECT tag_id FROM asset_tags WHERE asset_id=?1) ORDER BY name").map_err(db)?;
        let rows = stmt
            .query_map([asset.map(|a| a.to_string())], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(db)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db)
    }
    pub fn delete_tag(&self, id: i64) -> Result<()> {
        self.0
            .execute("DELETE FROM tags WHERE id=?", [id])
            .map_err(db)?;
        Ok(())
    }
    pub fn tag_assets(&mut self, tag: i64, ids: &[AssetId], include: bool) -> Result<()> {
        let tx = self.0.transaction().map_err(db)?;
        let sql = if include {
            "INSERT OR IGNORE INTO asset_tags(tag_id,asset_id) VALUES(?,?)"
        } else {
            "DELETE FROM asset_tags WHERE tag_id=? AND asset_id=?"
        };
        for id in ids {
            tx.execute(sql, params![tag, id.to_string()]).map_err(db)?;
        }
        tx.commit().map_err(db)
    }
    pub fn save_preset(&self, name: &str, spec: &str) -> Result<i64> {
        if name.trim().is_empty()
            || !serde_json::from_str::<serde_json::Value>(spec).is_ok_and(|v| v.is_object())
        {
            return Err(PikaError::Invalid("预设名称或参数"));
        }
        self.0
            .execute(
                "INSERT INTO border_presets(name,spec) VALUES(?,?)",
                params![name.trim(), spec],
            )
            .map_err(db)?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn list_presets(&self) -> Result<Vec<(i64, String, String)>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,name,spec FROM border_presets ORDER BY id DESC")
            .map_err(db)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db)
    }
    pub fn delete_preset(&self, id: i64) -> Result<()> {
        self.0
            .execute("DELETE FROM border_presets WHERE id=?", [id])
            .map_err(db)?;
        Ok(())
    }
    pub fn create_collection(&self, name: &str) -> Result<i64> {
        if name.trim().is_empty() {
            return Err(PikaError::Invalid("集合名称"));
        }
        self.0
            .execute("INSERT INTO collections(name) VALUES(?)", [name.trim()])
            .map_err(db)?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn collections(&self) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,name FROM collections ORDER BY id")
            .map_err(db)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db)
    }
    pub fn membership(&self, collection: i64, id: AssetId, include: bool) -> Result<()> {
        let sql = if include {
            "INSERT OR IGNORE INTO collection_items(collection_id,asset_id) VALUES(?,?)"
        } else {
            "DELETE FROM collection_items WHERE collection_id=? AND asset_id=?"
        };
        self.0
            .execute(sql, params![collection, id.to_string()])
            .map_err(db)?;
        Ok(())
    }
    pub fn preference(&self, key: &str) -> Result<Option<String>> {
        self.0
            .query_row("SELECT value FROM preferences WHERE key=?", [key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db)
    }
    pub fn save_preference(&self, key: &str, value: &str) -> Result<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO preferences VALUES(?,?)",
                [key, value],
            )
            .map_err(db)?;
        Ok(())
    }
    pub fn save_edit(&mut self, id: AssetId, edit: EditState) -> Result<EditState> {
        self.edit(id, |e| *e = edit)
    }
    fn edit(&mut self, id: AssetId, update: impl FnOnce(&mut EditState)) -> Result<EditState> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        let key = id.to_string();
        let raw: String = tx
            .query_row("SELECT edit FROM assets WHERE id=?", [&key], |r| r.get(0))
            .optional()
            .map_err(db)?
            .ok_or(PikaError::NotFound)?;
        let mut state: EditState = serde_json::from_str(&raw).map_err(db)?;
        state.validate()?;
        update(&mut state);
        state.validate()?;
        tx.execute(
            "UPDATE assets SET edit=?1 WHERE id=?2",
            params![serde_json::to_string(&state).map_err(db)?, key],
        )
        .map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(state)
    }
    pub fn set_rating(&mut self, id: AssetId, rating: u8) -> Result<EditState> {
        self.edit(id, |e| e.rating = rating)
    }
    pub fn set_flag(&mut self, id: AssetId, flag: i8) -> Result<EditState> {
        self.edit(id, |e| e.flag = flag)
    }
    pub fn set_crop(&mut self, id: AssetId, crop: NormalizedRect) -> Result<EditState> {
        self.edit(id, |e| e.crop = crop)
    }
    pub fn toggle_queue(&mut self, id: AssetId) -> Result<EditState> {
        self.edit(id, |e| e.queued = !e.queued)
    }
    pub fn rotate_cw90(&mut self, id: AssetId) -> Result<EditState> {
        self.edit(id, |e| {
            e.crop = rotate_crop_cw90(e.crop);
            e.rotation_deg = (e.rotation_deg + 90) % 360
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn asset(name: &str, time: i64) -> Asset {
        Asset::new(
            name.into(),
            time,
            Resource {
                provider: Provider::AndroidMediastore,
                source_id: name.into(),
                availability: Availability::Ready,
            },
        )
    }
    #[test]
    fn reopen_and_revoke() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("a.sqlite");
        let mut c = Catalog::open(&path).unwrap();
        assert_eq!(
            c.0.query_row("pragma journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "wal"
        );
        let a = asset("foo", 2);
        let id = c.upsert(&a).unwrap();
        assert_eq!(c.get(id).unwrap(), a);
        c.set_rating(id, 5).unwrap();
        c.set_flag(id, 1).unwrap();
        c.toggle_queue(id).unwrap();
        c.set_crop(
            id,
            NormalizedRect {
                x: 0.125,
                y: 0.25,
                w: 0.5,
                h: 0.5,
            },
        )
        .unwrap();
        let state = c.rotate_cw90(id).unwrap();
        assert_eq!(state.rotation_deg, 90);
        assert_eq!(state.crop.x, 0.25);
        assert_eq!(state.crop.y, 0.125);
        drop(c);
        let c = Catalog::open(path).unwrap();
        let mut refreshed = asset("foo", 3);
        refreshed.resource.availability = Availability::Revoked;
        assert_eq!(c.upsert(&refreshed).unwrap(), id);
        let new = c.get(id).unwrap();
        assert_eq!(new.edit, state);
        assert_eq!(new.resource.availability, Availability::Revoked)
    }
    #[test]
    fn invalid_writes_roll_back() {
        let mut c = Catalog::open(":memory:").unwrap();
        let a = asset("x", 0);
        assert!(matches!(c.toggle_queue(a.id), Err(PikaError::NotFound)));
        c.upsert(&a).unwrap();
        assert!(c.set_flag(a.id, -2).is_err());
        assert!(c.set_rating(a.id, 6).is_err());
        assert!(c
            .set_crop(
                a.id,
                NormalizedRect {
                    w: 0.,
                    ..Default::default()
                }
            )
            .is_err());
        assert_eq!(c.get(a.id).unwrap(), a);
    }
    #[test]
    fn preset_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let c = Catalog::open(&path).unwrap();
        let spec =
            r#"{"kind":"film","width":0.2,"watermark":"山","caption":true,"style":{"grain":1}}"#;
        assert!(c.save_preset("x", "[]").is_err());
        assert!(c.save_preset(" ", "{}").is_err());
        let id = c.save_preset("胶片", spec).unwrap();
        drop(c);
        let c = Catalog::open(path).unwrap();
        assert_eq!(
            c.list_presets().unwrap(),
            vec![(id, "胶片".into(), spec.into())]
        );
        c.delete_preset(id).unwrap();
        assert!(c.list_presets().unwrap().is_empty());
    }
    #[test]
    fn tag_intersection_and_sort() {
        let mut c = Catalog::open(":memory:").unwrap();
        let a = c.upsert(&asset("z.JPG", 1)).unwrap();
        let b = c.upsert(&asset("a.jpg", 2)).unwrap();
        let x = c.create_tag("山").unwrap();
        let y = c.create_tag("雪").unwrap();
        let album = c.create_collection("冬").unwrap();
        for id in [a, b] {
            c.membership(album, id, true).unwrap();
            c.set_flag(id, 1).unwrap();
        }
        c.set_rating(a, 5).unwrap();
        c.set_rating(b, 4).unwrap();
        c.tag_assets(x, &[a, b], true).unwrap();
        assert!(c.tag_assets(y, &[a, asset("missing", 3).id], true).is_err());
        assert_eq!(c.tags(Some(a)).unwrap().len(), 1);
        c.tag_assets(y, &[a], true).unwrap();
        let mut f = Filter {
            tags: vec![x, y],
            keyword: "jpg".into(),
            flag: Some(1),
            min_rating: 4,
            collection: Some(album),
            ..Default::default()
        };
        assert_eq!(c.list(&f).unwrap().len(), 1);
        c.tag_assets(y, &[b], true).unwrap();
        for (sort, first) in [(Sort::Name, b), (Sort::Rating, b), (Sort::TakenAt, a)] {
            f.sort = sort;
            for desc in [false, true] {
                f.descending = desc;
                assert_eq!(c.list(&f).unwrap()[usize::from(desc)].id, first);
            }
        }
        c.tag_assets(y, &[b], false).unwrap();
        assert_eq!(c.list(&f).unwrap()[0].id, a);
        c.delete_tag(x).unwrap();
        assert!(c.list(&f).unwrap().is_empty());
        assert!(c.tags(Some(b)).unwrap().is_empty());
    }
    #[test]
    fn filters() {
        let mut c = Catalog::open(":memory:").unwrap();
        let a = c.upsert(&asset("z", 1)).unwrap();
        let b = c.upsert(&asset("a", 2)).unwrap();
        c.set_rating(a, 4).unwrap();
        c.set_flag(a, -1).unwrap();
        c.toggle_queue(a).unwrap();
        assert_eq!(c.list(&Filter::default()).unwrap()[0].id, a);
        assert_eq!(
            c.list(&Filter {
                sort: Sort::Name,
                ..Default::default()
            })
            .unwrap()[0]
                .id,
            b
        );
        let f = Filter {
            sort: Sort::Rating,
            descending: true,
            ..Default::default()
        };
        assert_eq!(c.list(&f).unwrap()[0].id, a);
        let f = Filter {
            min_rating: 4,
            flag: Some(-1),
            queued: Some(true),
            ..f
        };
        assert_eq!(c.list(&f).unwrap().len(), 1);
        c.toggle_queue(a).unwrap();
        assert!(c.list(&f).unwrap().is_empty());
    }

    #[test]
    fn schema_and_future_version_are_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let c = Catalog::open(&path).unwrap();
        let count:i32 = c.0.query_row("SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('assets','collections','collection_items','tags','asset_tags','border_presets')", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 6);
        c.0.pragma_update(None, "user_version", CATALOG_VERSION + 1)
            .unwrap();
        drop(c);
        assert!(matches!(
            Catalog::open(&path),
            Err(PikaError::Unsupported(_))
        ));
        let version: u32 = Connection::open(path)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, CATALOG_VERSION + 1);
    }

    #[test]
    fn rejected_rotation_is_atomic() {
        let mut c = Catalog::open(":memory:").unwrap();
        let id = c.upsert(&asset("a", 1)).unwrap();
        let before = c
            .set_crop(
                id,
                NormalizedRect {
                    x: 0.1,
                    y: 0.3,
                    w: 0.4,
                    h: 0.2,
                },
            )
            .unwrap();
        c.0.execute_batch("CREATE TRIGGER reject_rotation BEFORE UPDATE ON assets BEGIN SELECT RAISE(ABORT,'blocked'); END;").unwrap();
        assert!(matches!(c.rotate_cw90(id), Err(PikaError::Catalog(_))));
        assert_eq!(c.get(id).unwrap().edit, before);
    }

    #[test]
    fn membership_and_combined_search() {
        let c = Catalog::open(":memory:").unwrap();
        let a = c.upsert(&asset("A%_1.JPEG", 2)).unwrap();
        c.upsert(&asset("A%_1.jpg", 1)).unwrap();
        let id = c.create_collection("册").unwrap();
        assert_eq!(c.collections().unwrap(), vec![(id, "册".into())]);
        let f = Filter {
            collection: Some(id),
            keyword: "a%_".into(),
            format: "jpg".into(),
            ..Default::default()
        };
        c.membership(id, a, true).unwrap();
        assert_eq!(c.list(&f).unwrap()[0].id, a);
        c.membership(id, a, false).unwrap();
        assert!(c.list(&f).unwrap().is_empty());
        assert!(c.membership(id + 1, a, true).is_err());
    }
}

#[cfg(test)]
mod extension_tests {
    use super::*;
    fn photo(name: &str) -> Asset {
        Asset::new(
            name.into(),
            1_700_000_000,
            Resource {
                provider: Provider::SandboxImport,
                source_id: name.into(),
                availability: Availability::Ready,
            },
        )
    }
    #[test]
    fn equipment_filters_and_atomic_rename() {
        let mut c = Catalog::open(":memory:").unwrap();
        let a = photo("a.NEF");
        let id = c.upsert(&a).unwrap();
        let b = c.upsert(&photo("b.jpg")).unwrap();
        c.set_metadata(id, "X", "35mm", "raw", Some(-123)).unwrap();
        c.set_metadata(b, "X", "50mm", "live", None).unwrap();
        c.set_flag(b, -1).unwrap();
        assert_eq!(
            c.list_equipment().unwrap(),
            (vec!["X".into()], vec!["35mm".into(), "50mm".into()])
        );
        let mut f = Filter {
            camera: Some("X".into()),
            hide_rejected: true,
            ..Default::default()
        };
        assert_eq!(c.list(&f).unwrap()[0].id, id);
        assert_eq!(c.list(&f).unwrap().len(), 1);
        f.lens = Some("50mm".into());
        assert!(c.list(&f).unwrap().is_empty());
        f.hide_rejected = false;
        f.media_kind = Some("live".into());
        assert_eq!(c.list(&f).unwrap()[0].id, b);
        f.media_kind = Some("video".into());
        assert!(c.list(&f).unwrap().is_empty());
        assert!(c.batch_rename(&[id, AssetId::new_v4()], "test").is_err());
        assert_eq!(c.get(id).unwrap().filename, a.filename);
        assert!(c.batch_rename(&[id], "../{name}").is_err());
        let names = c.batch_rename(&[id, b], "{date}-{name}-{index}").unwrap();
        assert!(names[0].ends_with("-a-1.NEF") && names[1].ends_with("-b-2.jpg"));
        let row = c.get(c.upsert(&a).unwrap()).unwrap();
        assert_eq!(row.filename, names[0]);
        assert_eq!(row.dhash, Some(-123));
        assert_eq!(row.resource, a.resource);
    }
    #[test]
    fn migrate_v2_preserves_library_and_draft_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v2");
        let mut c = Catalog::open(&path).unwrap();
        let id = c.upsert(&photo("old.jpg")).unwrap();
        let tag = c.create_tag("山").unwrap();
        c.tag_assets(tag, &[id], true).unwrap();
        let album = c.create_collection("旅途").unwrap();
        c.membership(album, id, true).unwrap();
        c.save_preset("胶片", "{}").unwrap();
        c.0.execute_batch("INSERT INTO quick_history(direction,peer,filename,bytes,status) VALUES('send','local','old.jpg',10,'success');
        INSERT INTO preferences VALUES('frame','{}'); DROP TABLE studio_draft; PRAGMA user_version=2;
        CREATE INDEX studio_draft ON assets(filename);").unwrap();
        drop(c);
        assert!(Catalog::open(&path).is_err());
        let conn = Connection::open(&path).unwrap();
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            2
        );
        conn.execute_batch("DROP INDEX studio_draft").unwrap();
        drop(conn);
        let c = Catalog::open(&path).unwrap();
        assert_eq!(
            c.list(&Filter {
                collection: Some(album),
                tags: vec![tag],
                ..Default::default()
            })
            .unwrap()[0]
                .id,
            id
        );
        assert_eq!(c.list_presets().unwrap()[0].1, "胶片");
        assert_eq!(c.list_quick_history().unwrap()[0].filename, "old.jpg");
        assert_eq!(
            c.0.query_row("SELECT value FROM preferences WHERE key='frame'", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "{}"
        );
        assert_eq!(c.load_studio_draft().unwrap(), None);
        c.save_studio_draft("{}").unwrap();
        let draft = r#"{"collage":true,"queue":["a","b"]}"#;
        c.save_studio_draft(draft).unwrap();
        for bad in ["[]", "null", "{"] {
            assert!(c.save_studio_draft(bad).is_err());
        }
        drop(c);
        let c = Catalog::open(&path).unwrap();
        assert_eq!(c.load_studio_draft().unwrap().as_deref(), Some(draft));
        c.clear_studio_draft().unwrap();
        drop(c);
        assert_eq!(
            Catalog::open(path).unwrap().load_studio_draft().unwrap(),
            None
        );
    }
    #[test]
    fn migrate_and_trim_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let mut c = Catalog::open(&path).unwrap();
        let id = c.upsert(&photo("old.jpg")).unwrap();
        c.set_flag(id, 1).unwrap();
        c.0.execute_batch("ALTER TABLE assets DROP COLUMN renamed; ALTER TABLE assets DROP COLUMN dhash; ALTER TABLE assets DROP COLUMN camera; ALTER TABLE assets DROP COLUMN lens; ALTER TABLE assets DROP COLUMN media_kind; PRAGMA user_version=1;").unwrap();
        drop(c);
        let c = Catalog::open(&path).unwrap();
        assert_eq!(c.get(id).unwrap().edit.flag, 1);
        assert_eq!(
            c.list(&Filter {
                media_kind: Some("photo".into()),
                ..Default::default()
            })
            .unwrap()
            .len(),
            1
        );
        for i in 0..35 {
            c.record_quick_transfer(&Transfer {
                id: 0,
                direction: "send".into(),
                peer: "local".into(),
                filename: i.to_string(),
                bytes: 42,
                status: "cancelled".into(),
                error: None,
                created_at: 0,
            })
            .unwrap()
        }
        drop(c);
        let c = Catalog::open(&path).unwrap();
        let rows = c.list_quick_history().unwrap();
        assert_eq!(rows.len(), 30);
        assert_eq!(rows[0].filename, "34");
        assert_eq!(rows[29].filename, "5");
        c.clear_quick_history().unwrap();
        assert!(c.list_quick_history().unwrap().is_empty());
    }
}
