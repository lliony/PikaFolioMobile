//! `.cube` 3D LUT 滤镜库导入、列表与删除。
use super::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, uniffi::Record)]
pub struct LutItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: u32,
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("luts.json")
}

fn read_index(dir: &Path) -> Vec<LutItem> {
    let Ok(text) = fs::read_to_string(index_path(dir)) else {
        return Vec::new();
    };
    let items: Vec<LutItem> = serde_json::from_str(&text).unwrap_or_default();
    items
        .into_iter()
        .filter(|item| Path::new(&item.path).is_file())
        .collect()
}

fn write_index(dir: &Path, items: &[LutItem]) -> Result<(), CoreError> {
    fs::create_dir_all(dir).map_err(d::PikaError::from)?;
    let tmp = dir.join("luts.json.tmp");
    let data = serde_json::to_vec_pretty(items)
        .map_err(|_| d::PikaError::Invalid("滤镜索引序列化失败"))?;
    fs::write(&tmp, data).map_err(d::PikaError::from)?;
    fs::rename(&tmp, index_path(dir)).map_err(d::PikaError::from)?;
    Ok(())
}

#[uniffi::export]
pub fn list_luts(dir: String) -> Result<Vec<LutItem>, CoreError> {
    Ok(read_index(Path::new(&dir)))
}

#[uniffi::export(default(display_name = None))]
pub fn import_lut(
    dir: String,
    source_path: String,
    display_name: Option<String>,
) -> Result<LutItem, CoreError> {
    let bytes = fs::read(&source_path).map_err(d::PikaError::from)?;
    let parsed = pika_render::lut::parse_cube_lut(&bytes)?;
    let root = Path::new(&dir);
    fs::create_dir_all(root).map_err(d::PikaError::from)?;
    let id = d::AssetId::new_v4().to_string();
    let target = root.join(format!("{id}.cube"));
    fs::write(&target, &bytes).map_err(d::PikaError::from)?;

    let fallback_name = Path::new(&source_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未命名滤镜")
        .trim()
        .to_owned();
    let name = display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| (!parsed.title.is_empty()).then_some(parsed.title))
        .unwrap_or(fallback_name);

    let item = LutItem {
        id,
        name,
        path: target.to_string_lossy().into_owned(),
        size: parsed.size as u32,
    };
    let mut items = read_index(root);
    items.insert(0, item.clone());
    write_index(root, &items)?;
    Ok(item)
}

#[uniffi::export]
pub fn delete_lut(dir: String, id: String) -> Result<(), CoreError> {
    let root = Path::new(&dir);
    let mut items = read_index(root);
    if let Some(pos) = items.iter().position(|i| i.id == id) {
        let removed = items.remove(pos);
        let _ = fs::remove_file(&removed.path);
        write_index(root, &items)?;
    }
    Ok(())
}
