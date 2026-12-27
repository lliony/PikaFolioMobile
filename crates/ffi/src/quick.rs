use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    net::SocketAddr,
    path::Path,
    sync::Arc,
    time::Duration,
};
type Api<T> = Result<T, CoreError>;
fn bad() -> CoreError {
    CoreError::Invalid {
        detail: "无效的快传地址、文件名或响应".into(),
    }
}
fn ioerr(e: io::Error) -> CoreError {
    d::PikaError::Io(e).into()
}
fn net(_: ureq::Error) -> CoreError {
    CoreError::Io {
        detail: "请检查局域网、配对凭据和桌面授权".into(),
    }
}
fn key(s: &str) -> Api<&str> {
    if s.is_empty()
        || s.len() > 128
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        Err(bad())
    } else {
        Ok(s)
    }
}
fn name(s: &str) -> Api<&str> {
    if s.is_empty()
        || s.len() > 240
        || s.starts_with('.')
        || s.contains(['/', '\\', ':'])
        || s.chars().any(char::is_control)
    {
        Err(bad())
    } else {
        Ok(s)
    }
}
fn field<'a>(v: &'a Value, k: &str) -> Api<&'a str> {
    v[k].as_str().ok_or_else(bad)
}
fn parse(address: &str) -> Api<(SocketAddr, &str)> {
    let address = address
        .trim()
        .strip_prefix("http://")
        .unwrap_or(address.trim());
    let (host, secret) = address.split_once('#').unwrap_or((address, ""));
    let addr: SocketAddr = host.trim_end_matches('/').parse().map_err(|_| bad())?;
    let private = match addr.ip() {
        std::net::IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        std::net::IpAddr::V6(a) => {
            a.is_unique_local() || a.is_loopback() || a.is_unicast_link_local()
        }
    };
    if !private || addr.port() == 0 {
        return Err(bad());
    }
    if !secret.is_empty() {
        key(secret)?;
    }
    Ok((addr, secret))
}
#[derive(uniffi::Record)]
pub struct QuickFile {
    pub id: String,
    pub name: String,
    pub size: u64,
}
#[derive(uniffi::Record)]
pub struct QuickStatus {
    pub approved: bool,
    pub upload: bool,
    pub download: bool,
}
#[derive(uniffi::Object)]
pub struct QuickClient {
    base: String,
    agent: ureq::Agent,
    token: String,
    code: String,
}
impl QuickClient {
    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base, path)
    }
    fn auth(&self) -> String {
        format!("Bearer {}", self.token)
    }
    fn json(&self, path: &str, body: Option<Value>) -> Api<Value> {
        let url = self.url(path);
        let mut reply = if let Some(body) = body {
            let mut req = self
                .agent
                .post(url)
                .header("Content-Type", "application/json");
            if !self.token.is_empty() {
                req = req.header("Authorization", self.auth());
            }
            req.send(body.to_string().as_bytes())
        } else {
            self.agent
                .get(url)
                .header("Authorization", self.auth())
                .call()
        }
        .map_err(net)?;
        if !reply.status().is_success() {
            return Err(bad());
        }
        let data = reply
            .body_mut()
            .with_config()
            .limit(4 << 20)
            .read_to_vec()
            .map_err(net)?;
        serde_json::from_slice(&data).map_err(|_| bad())
    }
}
#[uniffi::export]
impl QuickClient {
    #[uniffi::constructor]
    pub fn new(address: String, pin: String, token: Option<String>) -> Api<Arc<Self>> {
        let (addr, secret) = parse(&address)?;
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        let mut c = Self {
            agent,
            base: format!("http://{addr}/api/v1"),
            token: String::new(),
            code: String::new(),
        };
        if let Some(t) = token {
            c.token = key(&t)?.into()
        } else {
            if secret.is_empty()
                && (pin.is_empty() || pin.len() > 16 || !pin.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(bad());
            }
            let r=c.json("pair",Some(json!({"name":"PikaFolio Mobile","pin":if secret.is_empty(){pin.as_str()}else{""},"secret":secret})))?;
            c.token = key(field(&r, "token")?)?.into();
            c.code = key(field(&r, "code")?)?.into();
        }
        Ok(Arc::new(c))
    }
    pub fn pairing_code(&self) -> String {
        self.code.clone()
    }
    pub fn status(&self) -> Api<QuickStatus> {
        let r = self.json("status", None)?;
        Ok(QuickStatus {
            approved: r["approved"] == true,
            upload: r["upload"] == true,
            download: r["download"] == true,
        })
    }
    pub fn files(&self) -> Api<Vec<QuickFile>> {
        let r = self.json("shares/current", None)?;
        r.as_array()
            .ok_or_else(bad)?
            .iter()
            .map(|v| {
                Ok(QuickFile {
                    id: key(field(v, "id")?)?.into(),
                    name: name(field(v, "name")?)?.into(),
                    size: v["size"].as_u64().ok_or_else(bad)?,
                })
            })
            .collect()
    }
    pub fn receive(
        &self,
        item: QuickFile,
        directory: String,
        catalog: Arc<CatalogHandle>,
    ) -> Api<String> {
        name(&item.name)?;
        let id = key(&item.id)?;
        if !(1..=128 * 1024 * 1024).contains(&item.size) {
            return Err(bad());
        }
        let dir = Path::new(&directory);
        std::fs::create_dir_all(dir).map_err(ioerr)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(ioerr)?;
        let reply = self
            .agent
            .get(self.url(&format!("shares/current/files/{id}/original")))
            .header("Authorization", self.auth())
            .call()
            .map_err(net)?;
        if reply.status() != 200 {
            return Err(bad());
        }
        let count = io::copy(
            &mut reply.into_body().into_reader().take(item.size + 1),
            &mut tmp,
        )
        .map_err(ioerr)?;
        if count != item.size {
            return Err(bad());
        }
        let reader = image::ImageReader::open(tmp.path())
            .map_err(ioerr)?
            .with_guessed_format()
            .map_err(ioerr)?;
        let ext = match reader.format() {
            Some(image::ImageFormat::Jpeg) => "jpg",
            Some(image::ImageFormat::Png) => "png",
            Some(image::ImageFormat::WebP) => "webp",
            _ => {
                return Err(CoreError::Unsupported {
                    detail: "仅接收 JPEG、PNG、WebP".into(),
                })
            }
        };
        let (w, h) = reader.into_dimensions().map_err(|_| bad())?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 50_000_000 {
            return Err(bad());
        }
        let filename = format!("{}.{ext}", d::AssetId::new_v4());
        let path = dir.join(&filename);
        tmp.persist_noclobber(&path).map_err(|e| ioerr(e.error))?;
        let uri = if dir.file_name().is_some_and(|v| v == "PikaPhotos") {
            format!("file:{filename}")
        } else {
            format!("file://{}", path.display())
        };
        if let Err(e) = catalog.upsert(uri, item.name, 0, d::EditState::default().into()) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(path.to_string_lossy().into_owned())
    }
    pub fn send_photo(&self, path: String, filename: String) -> Api<()> {
        const BLOCK: usize = 4 * 1024 * 1024;
        let mut f = File::open(path).map_err(ioerr)?;
        let size = f.metadata().map_err(ioerr)?.len();
        let mut hash = Sha256::new();
        io::copy(&mut f, &mut hash).map_err(ioerr)?;
        let entry = json!({"name": name(&filename)?, "size": size, "hash": format!("{:x}",hash.finalize())});
        let plan = self.json("transfers", Some(json!([entry])))?;
        let batch = key(field(&plan, "id")?)?;
        let slot = &plan["files"][0];
        let file = key(field(slot, "id")?)?;
        let offset = slot["offset"].as_u64().ok_or_else(bad)?;
        if offset > size || (offset != size && !offset.is_multiple_of(BLOCK as u64)) {
            return Err(bad());
        }
        use std::io::{Seek, SeekFrom};
        f.seek(SeekFrom::Start(offset)).map_err(ioerr)?;
        let mut buf = vec![0; BLOCK];
        for pos in (offset..size).step_by(BLOCK) {
            let len = (size - pos).min(BLOCK as u64) as usize;
            f.read_exact(&mut buf[..len]).map_err(ioerr)?;
            let url = self.url(&format!(
                "transfers/{batch}/files/{file}/chunks/{}",
                pos / BLOCK as u64
            ));
            let r = self
                .agent
                .put(url)
                .header("Authorization", self.auth())
                .send(&buf[..len])
                .map_err(net)?;
            if !r.status().is_success() {
                return Err(bad());
            }
        }
        if self.json(&format!("transfers/{batch}/complete"), Some(json!({})))? != 1 {
            return Err(bad());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    #[test]
    fn paths_and_urls() {
        for item in ["../file.jpg", "/tmp/x", "x\\y", "..", "a\0b", "C:foo"] {
            assert!(name(item).is_err());
        }
        for addr in [
            "http://example.org:1234",
            "http://8.8.8.8:80",
            "127.0.0.1:80/../foo",
            "127.0.0.1:1/#x\ny",
        ] {
            assert!(parse(addr).is_err());
        }
        assert_eq!(parse("http://192.168.0.2:8080/#abcd").unwrap().1, "abcd");
    }
    #[test]
    fn paired_roundtrip() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = io::Cursor::new(Vec::new());
        image::RgbImage::new(5, 6)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let data = bytes.into_inner();
        let server = std::thread::spawn(move || {
            for path in [
                "pair",
                "status",
                "shares/current",
                "shares/current/files/a/original",
                "transfers",
                "transfers/b/files/a/chunks/0",
                "transfers/b/complete",
            ] {
                let (mut sock, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&sock);
                let mut headers = String::new();
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    headers.push_str(&line)
                }
                assert!(headers.contains(&format!("/api/v1/{path} HTTP")));
                let lower = headers.to_lowercase();
                if path != "pair" {
                    assert!(lower.contains("authorization: bearer test"))
                }
                let n = lower
                    .lines()
                    .find_map(|v| v.strip_prefix("content-length: "))
                    .map_or(0, |v| v.parse().unwrap());
                let mut body = vec![0; n];
                reader.read_exact(&mut body).unwrap();
                let result = match path {
                    "pair" => {
                        assert_eq!(
                            serde_json::from_slice::<Value>(&body).unwrap()["pin"],
                            "123456"
                        );
                        json!({"token":"test","code":"ABC123"})
                    }
                    "status" => json!({"approved":true,"upload":true,"download":true}),
                    "shares/current" => json!([{"name":"山.png","id":"a","size":data.len()}]),
                    "transfers" => {
                        assert_eq!(
                            serde_json::from_slice::<Value>(&body).unwrap()[0]["hash"],
                            format!("{:x}", Sha256::digest(&data))
                        );
                        json!({"id":"b","files":[{"id":"a","offset":0}]})
                    }
                    "transfers/b/files/a/chunks/0" => {
                        assert_eq!(body, data);
                        json!(true)
                    }
                    _ => json!(1),
                };
                let payload = if path.ends_with("original") {
                    data.clone()
                } else {
                    result.to_string().into_bytes()
                };
                write!(
                    sock,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                )
                .unwrap();
                sock.write_all(&payload).unwrap();
            }
        });
        let c = QuickClient::new(address, "123456".into(), None).unwrap();
        assert_eq!(c.pairing_code(), "ABC123");
        assert!(c.status().unwrap().approved);
        let item = c.files().unwrap().pop().unwrap();
        let db = CatalogHandle::new(":memory:".into()).unwrap();
        let dest = dir.path().to_string_lossy().to_string();
        assert!(c
            .receive(
                QuickFile {
                    id: "../x".into(),
                    name: "x.png".into(),
                    size: 10
                },
                dest.clone(),
                db.clone()
            )
            .is_err());
        let path = c.receive(item, dest, db.clone()).unwrap();
        assert!(Path::new(&path).starts_with(dir.path()));
        assert_eq!(
            db.search(SearchFilter {
                tags: vec![],
                min_rating: 0,
                flag: None,
                queued: None,
                format: String::new(),
                collection: None,
                keyword: String::new(),
                order: OrderBy::Date,
                descending: false
            })
            .unwrap()
            .len(),
            1
        );
        c.send_photo(path, "山.png".into()).unwrap();
        server.join().unwrap();
    }
}
