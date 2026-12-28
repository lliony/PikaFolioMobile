//! 机身库有独立的文件和生命周期，不参加图库迁移或缓存清理。
use super::db;
use base64::{engine::general_purpose::STANDARD, Engine};
use pika_domain::{devices::*, AssetId, PikaError, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Read, Write},
    path::Path,
};

pub const MIB: u64 = 1024 * 1024;
pub struct DeviceStore(Connection);
#[derive(Default, Debug, PartialEq)]
pub struct PackSummary {
    pub added: u32,
    pub replaced: u32,
    pub net_bytes: u64,
}
pub struct PackExport {
    pub exported_count: u32,
    pub skipped_custom_count: u32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Item<'a> {
    name: &'a str,
    rect: ScreenRect,
    png: &'a str,
}

fn registered(name: &str) -> Result<&'static DeviceEntry> {
    REGISTRY
        .iter()
        .find(|e| e.status != DeviceStatus::Builtin && e.asset == name)
        .ok_or(PikaError::Invalid("未登记的机身视图"))
}
fn check_png(bytes: &[u8]) -> Result<()> {
    let bad = PikaError::Invalid("请选择 2–2048 像素、18 MiB 以内的透明 PNG");
    if bytes.len() > 18 * MIB as usize {
        return Err(bad);
    }
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|_| PikaError::Invalid("无法读取 PNG"))?;
    if w.min(h) < 2 || w.max(h) > 2048 {
        return Err(bad);
    }
    let im = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|_| PikaError::Invalid("PNG 损坏"))?
        .into_rgba8();
    if !im.pixels().any(|p| p[3] < 255) || !im.pixels().any(|p| p[3] > 0) {
        return Err(bad);
    }
    Ok(())
}
fn total(c: &Connection) -> Result<u64> {
    c.query_row("SELECT coalesce(sum(length(png)),0) FROM bodies", [], |r| {
        r.get(0)
    })
    .map_err(db)
}
fn capacity(size: u64) -> Result<()> {
    if size > 71 * MIB {
        Err(PikaError::Invalid("机身库超过 71 MiB，请先删除闲置视图"))
    } else {
        Ok(())
    }
}
fn save(
    c: &Connection,
    key: &str,
    rect: ScreenRect,
    png: &[u8],
    custom: Option<(&str, &str)>,
) -> Result<()> {
    rect.validate()?;
    check_png(png)?;
    let (name, family) = custom.unwrap_or_default();
    c.execute(
        "INSERT OR REPLACE INTO bodies(asset,rect,png,is_custom,name,family) VALUES(?,?,?,?,?,?)",
        params![
            key,
            serde_json::to_string(&rect).map_err(db)?,
            png,
            custom.is_some(),
            name,
            family
        ],
    )
    .map_err(db)?;
    Ok(())
}
impl DeviceStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let c = Connection::open(path).map_err(db)?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS bodies(asset TEXT PRIMARY KEY NOT NULL,rect TEXT NOT NULL,png BLOB NOT NULL,is_custom INTEGER NOT NULL,name TEXT NOT NULL,family TEXT NOT NULL)").map_err(db)?;
        Ok(Self(c))
    }
    pub fn list(&self) -> Result<Vec<DeviceEntry>> {
        let mut rows = REGISTRY.clone();
        let mut stmt = self
            .0
            .prepare(
                "SELECT asset,rect,length(png),is_custom,name,family FROM bodies ORDER BY name",
            )
            .map_err(db)?;
        let mut q = stmt.query([]).map_err(db)?;
        while let Some(r) = q.next().map_err(db)? {
            let asset: String = r.get(0).map_err(db)?;
            let rect: ScreenRect =
                serde_json::from_str(&r.get::<_, String>(1).map_err(db)?).map_err(db)?;
            rect.validate()?;
            let bytes = r.get(2).map_err(db)?;
            if r.get::<_, bool>(3).map_err(db)? {
                rows.push(DeviceEntry {
                    camera_id: asset.clone(),
                    brand: "自定义".into(),
                    name: r.get(4).map_err(db)?,
                    keywords: vec![],
                    family: r.get(5).map_err(db)?,
                    asset,
                    finish: None,
                    view_mode: "base".into(),
                    view_title: if r.get::<_, String>(5).map_err(db)? == "phone" {
                        "手机"
                    } else {
                        "相机"
                    }
                    .into(),
                    rect,
                    status: DeviceStatus::Installed,
                    is_custom: true,
                    bytes,
                });
            } else {
                let e = rows
                    .iter_mut()
                    .find(|e| e.asset == asset && e.status == DeviceStatus::Missing)
                    .ok_or(PikaError::Invalid("未登记视图"))?;
                e.rect = rect;
                e.status = DeviceStatus::Installed;
                e.bytes = bytes;
            }
        }
        Ok(rows)
    }
    pub fn read_device_png(&self, asset: &str) -> Result<Vec<u8>> {
        for phone in [false, true] {
            if generic(phone).asset == asset {
                return Ok(builtin_png(phone).to_vec());
            }
        }
        self.0
            .query_row("SELECT png FROM bodies WHERE asset=?", [asset], |r| {
                r.get(0)
            })
            .map_err(db)
    }
    pub fn import_device_png(
        &mut self,
        asset: &str,
        rect: ScreenRect,
        png: &[u8],
        custom: Option<(&str, &str)>,
    ) -> Result<String> {
        let key = if let Some((name, family)) = custom {
            if !asset.is_empty()
                || name.trim().is_empty()
                || name.chars().count() > 64
                || name.chars().any(char::is_control)
                || !matches!(family, "phone" | "camera")
            {
                return Err(PikaError::Invalid("自定义机身需要 1–64 字名称和有效类型"));
            }
            format!("custom-{}", AssetId::new_v4())
        } else {
            registered(asset)?.asset.clone()
        };
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        save(&tx, &key, rect, png, custom)?;
        capacity(total(&tx)?)?;
        tx.commit().map_err(db)?;
        Ok(key)
    }
    pub fn remove_device_body(&mut self, asset: &str) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        if let Ok(base) = registered(asset) {
            if base.view_mode == "base" {
                for v in REGISTRY
                    .iter()
                    .filter(|v| v.camera_id == base.camera_id && v.asset != asset)
                {
                    if tx
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM bodies WHERE asset=?)",
                            [&v.asset],
                            |r| r.get::<_, bool>(0),
                        )
                        .map_err(db)?
                    {
                        return Err(PikaError::Invalid("请先删除配色和翻转视图"));
                    }
                }
            }
        }
        if tx
            .execute("DELETE FROM bodies WHERE asset=?", [asset])
            .map_err(db)?
            == 0
        {
            return Err(PikaError::NotFound);
        }
        tx.commit().map_err(db)
    }
    pub fn inspect_pikabodies(&mut self, path: &Path) -> Result<PackSummary> {
        self.pack(path, false)
    }
    pub fn import_pikabodies(&mut self, path: &Path) -> Result<PackSummary> {
        self.pack(path, true)
    }
    fn pack(&mut self, path: &Path, commit: bool) -> Result<PackSummary> {
        let file = std::fs::File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() > 96 * MIB {
            return Err(PikaError::Invalid("请选择不超过 96 MiB 的素材包"));
        }
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        file.take(96 * MIB + 1).read_to_end(&mut bytes)?;
        if bytes.len() > 96 * MIB as usize {
            return Err(PikaError::Invalid("素材包超过 96 MiB"));
        }
        let items: Vec<Item> =
            serde_json::from_slice(&bytes).map_err(|_| PikaError::Invalid("素材包 JSON 无效"))?;
        if items.is_empty() || items.len() > 117 {
            return Err(PikaError::Invalid("素材包应包含 1–117 个视图"));
        }
        let mut names = HashSet::new();
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        let mut summary = PackSummary::default();
        for item in items {
            registered(item.name)?;
            if !names.insert(item.name) || item.png.len() > 24 * MIB as usize {
                return Err(PikaError::Invalid("重复或过大的机身"));
            }
            if tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM bodies WHERE asset=?)",
                    [item.name],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(db)?
            {
                summary.replaced += 1
            } else {
                summary.added += 1
            }
            let png = STANDARD
                .decode(item.png)
                .map_err(|_| PikaError::Invalid("机身编码无效"))?;
            save(&tx, item.name, item.rect, &png, None)?;
        }
        summary.net_bytes = total(&tx)?;
        capacity(summary.net_bytes)?;
        if commit {
            tx.commit().map_err(db)?
        } else {
            tx.rollback().map_err(db)?
        }
        Ok(summary)
    }
    pub fn export_pikabodies(&mut self, mut writer: impl Write) -> Result<PackExport> {
        let tx = self.0.transaction().map_err(db)?;
        let mut result = PackExport {
            exported_count: 0,
            skipped_custom_count: 0,
        };
        writer.write_all(b"[")?;
        {
            let mut stmt = tx
                .prepare("SELECT asset,rect,is_custom FROM bodies ORDER BY asset")
                .map_err(db)?;
            let mut rows = stmt.query([]).map_err(db)?;
            while let Some(r) = rows.next().map_err(db)? {
                if r.get::<_, bool>(2).map_err(db)? {
                    result.skipped_custom_count += 1;
                    continue;
                }
                let name: String = r.get(0).map_err(db)?;
                registered(&name)?;
                let rect = serde_json::from_str(&r.get::<_, String>(1).map_err(db)?).map_err(db)?;
                let png: Vec<u8> = tx
                    .query_row("SELECT png FROM bodies WHERE asset=?", [&name], |r| {
                        r.get(0)
                    })
                    .map_err(db)?;
                if result.exported_count > 0 {
                    writer.write_all(b",")?
                }
                serde_json::to_writer(
                    &mut writer,
                    &Item {
                        name: &name,
                        rect,
                        png: &STANDARD.encode(png),
                    },
                )
                .map_err(db)?;
                result.exported_count += 1;
            }
        }
        writer.write_all(b"]")?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pack_rollback_private_roundtrip_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("devices.sqlite");
        let pack = dir.path().join("devices.pikabodies");
        let mut db = DeviceStore::open(&file).unwrap();
        let key = "sony-a7c2.png";
        let flip = "sony-a7c2-flip.png";
        let rect = registered(key).unwrap().rect;
        let item = |name: &str, phone: bool| serde_json::json!({"name":name,"rect":rect,"png":STANDARD.encode(builtin_png(phone))});
        let write = |v: Vec<serde_json::Value>| {
            std::fs::write(&pack, serde_json::to_vec(&v).unwrap()).unwrap()
        };
        write(vec![item(key, false), item(flip, true)]);
        assert_eq!(db.inspect_pikabodies(&pack).unwrap().added, 2);
        assert_eq!(total(&db.0).unwrap(), 0);
        let size = db.import_pikabodies(&pack).unwrap().net_bytes;
        assert_eq!(
            db.inspect_pikabodies(&pack).unwrap(),
            PackSummary {
                added: 0,
                replaced: 2,
                net_bytes: size
            }
        );
        for bad in [key, "../private.png", "pikafolio-camera.png"] {
            write(vec![item(key, true), item(bad, true)]);
            assert!(db.import_pikabodies(&pack).is_err());
            assert_eq!(db.read_device_png(key).unwrap(), builtin_png(false));
        }
        let id = db
            .import_device_png("", rect, builtin_png(true), Some(("私有", "phone")))
            .unwrap();
        drop(db);
        let mut db = DeviceStore::open(&file).unwrap();
        assert!(db
            .list()
            .unwrap()
            .iter()
            .any(|r| r.is_custom && r.camera_id == id));
        let mut buf = vec![];
        let report = db.export_pikabodies(&mut buf).unwrap();
        assert_eq!((report.exported_count, report.skipped_custom_count), (2, 1));
        let items: Vec<Item> = serde_json::from_slice(&buf).unwrap();
        assert_eq!(items[0].name, flip);
        assert_eq!(items[1].name, key);
        std::fs::write(&pack, buf).unwrap();
        assert_eq!(db.import_pikabodies(&pack).unwrap().replaced, 2);
        assert!(db.remove_device_body(key).is_err());
        for name in [flip, key, &id] {
            db.remove_device_body(name).unwrap();
        }
        assert_eq!(total(&db.0).unwrap(), 0);
    }
    #[test]
    fn dimensions_alpha_rect_and_quota() {
        for (w, alpha) in [(1, 255), (2049, 255), (3, 0), (3, 255)] {
            let mut data = std::io::Cursor::new(vec![]);
            image::RgbaImage::from_pixel(w, 2, image::Rgba([0, 0, 0, alpha]))
                .write_to(&mut data, image::ImageFormat::Png)
                .unwrap();
            assert!(check_png(data.get_ref()).is_err());
        }
        assert!(capacity(71 * MIB).is_ok());
        assert!(capacity(71 * MIB + 1).is_err());
        assert!(ScreenRect {
            x: f64::NAN,
            ..generic(false).rect
        }
        .validate()
        .is_err());
    }
}

#[test]
fn invalid_pack_and_capacity_do_not_change_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid.pikabodies");
    let mut store = DeviceStore::open(dir.path().join("bodies.sqlite")).unwrap();
    std::fs::File::create(&path)
        .unwrap()
        .set_len(96 * MIB + 1)
        .unwrap();
    assert!(store.inspect_pikabodies(&path).is_err());
    for invalid in [
        b"\xff".as_slice(),
        b"[]",
        br#"[{"name":"leica-m11.png","rect":{"x":0,"y":0,"w":1,"h":1,"radius":0},"png":"?"}]"#,
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert!(store.import_pikabodies(&path).is_err());
    }
    let key = "leica-m11.png";
    let rect = generic(false).rect;
    store
        .import_device_png(key, rect, builtin_png(false), None)
        .unwrap();
    // 用 SQLite 隔离夹具填满净容量，验证新增失败后仍保留原图。
    let remaining = 71 * MIB - total(&store.0).unwrap();
    store
        .0
        .execute(
            "INSERT INTO bodies VALUES('fixture','{}',zeroblob(?),1,'私有','camera')",
            [remaining],
        )
        .unwrap();
    assert!(store
        .import_device_png("", rect, builtin_png(true), Some(("另一个", "phone")))
        .is_err());
    assert_eq!(total(&store.0).unwrap(), 71 * MIB);
    assert_eq!(store.read_device_png(key).unwrap(), builtin_png(false));
}
