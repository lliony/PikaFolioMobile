use super::*;

pub struct Transfer {
    pub id: i64,
    pub direction: String,
    pub peer: String,
    pub filename: String,
    pub bytes: u64,
    pub status: String,
    pub error: Option<String>,
    pub created_at: i64,
}

pub fn media_kind(filename: &str) -> &'static str {
    match filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "webm" | "3gp" => "video",
        "dng" | "raw" | "nef" | "nrw" | "cr2" | "cr3" | "arw" | "raf" | "3fr" | "orf" | "rw2"
        | "pef" | "srw" | "iiq" | "rwl" | "erf" | "mos" | "kdc" | "dcr" | "x3f" | "mef" | "srf"
        | "sr2" | "crw" => "raw",
        _ => "photo",
    }
}

impl Catalog {
    pub fn set_metadata(
        &self,
        id: AssetId,
        camera: &str,
        lens: &str,
        kind: &str,
        hash: Option<i64>,
    ) -> Result<()> {
        if !matches!(kind, "photo" | "raw" | "live" | "video") {
            return Err(PikaError::Invalid("媒体类型"));
        }
        let count = self
            .0
            .execute(
                "UPDATE assets SET camera=nullif(trim(?),''),
        lens=nullif(trim(?),''),media_kind=?,dhash=coalesce(?,dhash) WHERE id=?",
                params![camera, lens, kind, hash, id.to_string()],
            )
            .map_err(db)?;
        if count == 0 {
            return Err(PikaError::NotFound);
        }
        Ok(())
    }
    pub fn list_equipment(&self) -> Result<(Vec<String>, Vec<String>)> {
        let list = |field: &str| {
            let mut stmt=self.0.prepare(&format!("SELECT DISTINCT {field} FROM assets WHERE {field} IS NOT NULL ORDER BY {field}")).map_err(db)?;
            let rows = stmt.query_map([], |r| r.get(0)).map_err(db)?;
            rows.collect::<rusqlite::Result<_>>().map_err(db)
        };
        Ok((list("camera")?, list("lens")?))
    }
    pub fn batch_rename(&mut self, ids: &[AssetId], template: &str) -> Result<Vec<String>> {
        let template = template.trim();
        let literal = template
            .replace("{name}", "")
            .replace("{date}", "")
            .replace("{index}", "");
        if template.is_empty() || template.len() > 240 || literal.contains(['{', '}']) {
            return Err(PikaError::Invalid("命名模板"));
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        let mut names = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (i, id) in ids.iter().enumerate() {
            if !seen.insert(id) {
                return Err(PikaError::Invalid("重复资产"));
            }
            let key = id.to_string();
            let (old,date):(String,String)=tx.query_row("SELECT filename, strftime('%Y%m%d',CASE WHEN taken_at>100000000000 THEN taken_at/1000 ELSE taken_at END,'unixepoch','localtime') FROM assets WHERE id=?",[&key],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db)?.ok_or(PikaError::NotFound)?;
            let (stem, ext) = old
                .rfind('.')
                .map_or((old.as_str(), ""), |at| old.split_at(at));
            let mut new = template
                .replace("{index}", &(i + 1).to_string())
                .replace("{date}", &date)
                .replace("{name}", stem);
            if !new.to_lowercase().ends_with(&ext.to_lowercase()) {
                new.push_str(ext)
            }
            if new.starts_with('.')
                || new.len() > 240
                || new.contains(['/', '\\', ':'])
                || new.chars().any(char::is_control)
            {
                return Err(PikaError::Invalid("文件名"));
            }
            tx.execute(
                "UPDATE assets SET filename=?,renamed=1 WHERE id=?",
                params![new, key],
            )
            .map_err(db)?;
            names.push(new)
        }
        tx.commit().map_err(db)?;
        Ok(names)
    }
    pub fn import_quick(&self, asset: &Asset) -> Result<()> {
        let tx = self.0.unchecked_transaction().map_err(db)?;
        let id = self.upsert(asset)?;
        let name = "快传收件箱";
        let existing = tx
            .query_row(
                "SELECT id FROM collections WHERE name=? ORDER BY id LIMIT 1",
                [name],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        let album = match existing {
            Some(id) => id,
            None => self.create_collection(name)?,
        };
        self.membership(album, id, true)?;
        tx.commit().map_err(db)
    }
    pub fn record_quick_transfer(&self, t: &Transfer) -> Result<()> {
        self.0.execute("INSERT INTO quick_history(direction,peer,filename,bytes,status,error) VALUES(?,?,?,?,?,?)",params![t.direction,t.peer,t.filename,t.bytes,t.status,t.error]).map_err(db)?;
        Ok(())
    }
    pub fn list_quick_history(&self) -> Result<Vec<Transfer>> {
        let mut stmt=self.0.prepare("SELECT id,direction,peer,filename,bytes,status,error,created_at FROM quick_history ORDER BY id DESC LIMIT 30").map_err(db)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Transfer {
                    id: r.get(0)?,
                    direction: r.get(1)?,
                    peer: r.get(2)?,
                    filename: r.get(3)?,
                    bytes: r.get(4)?,
                    status: r.get(5)?,
                    error: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db)
    }
    pub fn clear_quick_history(&self) -> Result<()> {
        self.0
            .execute("DELETE FROM quick_history", [])
            .map_err(db)?;
        Ok(())
    }
}

impl Catalog {
    pub fn diagnostic_counts(&self) -> Result<(u64, u64, u64)> {
        self.0.query_row("SELECT (SELECT count(*) FROM assets),(SELECT count(*) FROM collections),(SELECT count(*) FROM tags)",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(db)
    }
}
