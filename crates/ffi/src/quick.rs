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
#[derive(Clone, Copy, uniffi::Enum)]
pub enum Delivery {
    Original,
    RenderedJpg,
    Preview2048,
}
#[derive(uniffi::Record)]
pub struct QuickUpload {
    pub filename: String,
    pub job: FrameJob,
    pub delivery: Delivery,
    #[uniffi(default=None)]
    pub device_store: Option<Arc<DeviceStoreHandle>>,
}
#[derive(uniffi::Record)]
pub struct QuickResult {
    pub item: QuickFile,
    pub path: Option<String>,
    pub error: Option<String>,
}
#[derive(Clone, uniffi::Record)]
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

    pub fn peer(&self) -> String {
        self.base
            .trim_start_matches("http://")
            .trim_end_matches("/api/v1")
            .to_owned()
    }
    pub fn receive(
        &self,
        item: QuickFile,
        directory: String,
        catalog: Arc<CatalogHandle>,
    ) -> Api<String> {
        let result = self.download(item.clone(), directory, &catalog);
        self.record(
            &catalog,
            "receive",
            &item.name,
            item.size,
            result.as_ref().err(),
        )?;
        result
    }
    pub fn receive_batch(
        &self,
        items: Vec<QuickFile>,
        directory: String,
        catalog: Arc<CatalogHandle>,
    ) -> Vec<QuickResult> {
        items
            .into_iter()
            .map(|item| {
                let result = self.receive(item.clone(), directory.clone(), catalog.clone());
                QuickResult {
                    item,
                    path: result.as_ref().ok().cloned(),
                    error: result.err().map(|e| e.to_string()),
                }
            })
            .collect()
    }
    pub fn retry_failed(
        &self,
        previous: Vec<QuickResult>,
        directory: String,
        catalog: Arc<CatalogHandle>,
    ) -> Vec<QuickResult> {
        self.receive_batch(
            previous
                .into_iter()
                .filter(|r| r.error.is_some())
                .map(|r| r.item)
                .collect(),
            directory,
            catalog,
        )
    }
    pub fn send_batch(
        &self,
        items: Vec<QuickUpload>,
        directory: String,
        catalog: Arc<CatalogHandle>,
    ) -> Vec<QuickResult> {
        items
            .into_iter()
            .map(|upload| {
                let mut item = QuickFile {
                    id: upload.job.id.clone(),
                    name: upload.filename.clone(),
                    size: 0,
                };
                let result = self.upload(upload, &directory, &mut item);
                let history = self.record(
                    &catalog,
                    "send",
                    &item.name,
                    item.size,
                    result.as_ref().err(),
                );
                QuickResult {
                    item,
                    path: None,
                    error: result.and(history).err().map(|e| e.to_string()),
                }
            })
            .collect()
    }
}
impl QuickClient {
    fn record(
        &self,
        catalog: &CatalogHandle,
        direction: &str,
        filename: &str,
        bytes: u64,
        error: Option<&CoreError>,
    ) -> Api<()> {
        let status = match error {
            None => "success",
            Some(CoreError::Cancelled) => "cancelled",
            _ => "failed",
        };
        catalog.record_quick_transfer(
            direction.into(),
            self.peer(),
            filename.into(),
            bytes.min(i64::MAX as u64),
            status.into(),
            error.map(ToString::to_string),
        )
    }
    fn upload(&self, upload: QuickUpload, directory: &str, item: &mut QuickFile) -> Api<()> {
        name(&item.name)?;
        let mut job = upload.job;
        let temp;
        let path = match upload.delivery {
            Delivery::Original => job.source.path,
            delivery => {
                temp = tempfile::tempdir_in(directory).map_err(ioerr)?;
                let dir = temp.path();
                let stem = Path::new(&item.name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(bad)?;
                if matches!(delivery, Delivery::Preview2048) {
                    item.name = format!("{stem}-2048.jpg");
                    let output = dir.join("preview.jpg");
                    let image = pika_export::read_photo(Path::new(&job.source.path))?;
                    let image = if image.width().max(image.height()) > 2048 {
                        image.thumbnail(2048, 2048)
                    } else {
                        image
                    };
                    image::codecs::jpeg::JpegEncoder::new_with_quality(
                        File::create(&output).map_err(ioerr)?,
                        84,
                    )
                    .encode_image(&image.to_rgb8())
                    .map_err(|_| bad())?;
                    output.to_string_lossy().into_owned()
                } else {
                    item.name = format!("{stem}-PikaFolio.jpg");
                    job.id = "photo".into();
                    let frame = job.frame.clone().ok_or_else(bad)?;
                    let spec = OutputSpec {
                        format: FileFormat::Jpg,
                        jpeg_quality: 92,
                        long_edge: 0,
                        display_p3: false,
                        preserve_exif: true,
                        adobe_rgb: false,
                    };
                    let row = export_batch(
                        vec![job],
                        dir.to_string_lossy().into_owned(),
                        frame,
                        spec,
                        None,
                        ExportToken::new(),
                        None,
                        upload.device_store,
                    )?
                    .pop()
                    .ok_or_else(bad)?;
                    row.output_path.ok_or_else(|| CoreError::Encode {
                        detail: row.failure.unwrap_or_default(),
                    })?
                }
            }
        };
        item.size = std::fs::metadata(&path).map_err(ioerr)?.len();
        self.send_photo(path, item.name.clone())
    }
    fn download(&self, item: QuickFile, directory: String, catalog: &CatalogHandle) -> Api<String> {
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
        let hash = pika_render::dhash(&pika_export::read_photo(tmp.path())?);
        let filename = format!("{}.{ext}", d::AssetId::new_v4());
        let path = dir.join(&filename);
        tmp.persist_noclobber(&path).map_err(|e| ioerr(e.error))?;
        let uri = if dir.file_name().is_some_and(|v| v == "PikaPhotos") {
            format!("file:{filename}")
        } else {
            format!("file://{}", path.display())
        };
        let mut asset = d::Asset::new(
            item.name,
            0,
            d::Resource {
                provider: d::Provider::SandboxImport,
                source_id: uri,
                availability: d::Availability::Ready,
            },
        );
        asset.dhash = Some(hash);
        let result = catalog.lock().and_then(|c| Ok(c.import_quick(&asset)?));
        if let Err(e) = result {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(path.to_string_lossy().into_owned())
    }
}
#[uniffi::export]
impl QuickClient {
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
    fn resume_and_reject_redirect() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let redirected = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let target = redirected.local_addr().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("photo.jpg");
        let mut data = vec![0; 4 << 20];
        data.extend_from_slice(b"last chunk");
        std::fs::write(&file, &data).unwrap();
        let server = std::thread::spawn(move || {
            for (path, reply) in [
                (
                    "transfers",
                    json!({"id":"b","files":[{"id":"a","offset":4<<20}]}),
                ),
                ("transfers/b/files/a/chunks/1", json!(true)),
                ("transfers/b/complete", json!(1)),
                ("status", json!(false)),
            ] {
                let (mut sock, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&sock);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.contains(&format!("/api/v1/{path} ")));
                let mut size = 0;
                loop {
                    line.clear();
                    assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_lowercase().strip_prefix("content-length: ") {
                        size = v.trim().parse().unwrap()
                    }
                }
                let mut bytes = vec![0; size];
                reader.read_exact(&mut bytes).unwrap();
                if path == "transfers" {
                    assert_eq!(
                        serde_json::from_slice::<Value>(&bytes).unwrap()[0]["hash"],
                        format!("{:x}", Sha256::digest(&data))
                    )
                }
                if path.ends_with("/1") {
                    assert_eq!(bytes, b"last chunk")
                }
                let status = if path == "status" {
                    format!("302 Found\r\nLocation: http://{target}/")
                } else {
                    "200 OK".into()
                };
                write!(
                    sock,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.to_string().len()
                )
                .unwrap();
            }
        });
        let c = QuickClient::new(addr.to_string(), String::new(), Some("token".into())).unwrap();
        c.send_photo(file.to_string_lossy().into_owned(), "photo.jpg".into())
            .unwrap();
        assert!(c.status().is_err());
        server.join().unwrap();
        redirected.set_nonblocking(true).unwrap();
        assert_eq!(
            redirected.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn paired_roundtrip() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = io::Cursor::new(Vec::new());
        image::RgbImage::new(2304, 144)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let data = bytes.into_inner();
        let server = std::thread::spawn(move || {
            let mut hash = Value::Null;
            let mut transfer = 0;
            let mut downloads = 0;
            for path in [
                "pair",
                "status",
                "shares/current",
                "shares/current/files/a/original",
                "shares/current/files/b/original",
                "shares/current/files/b/original",
                "transfers",
                "transfers/b/files/a/chunks/0",
                "transfers/b/complete",
                "transfers",
                "transfers/b/files/a/chunks/0",
                "transfers/b/complete",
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
                        transfer += 1;
                        let plan = serde_json::from_slice::<Value>(&body).unwrap();
                        hash = plan[0]["hash"].clone();
                        assert_eq!(
                            plan[0]["name"],
                            ["山.png", "山-2048.jpg", "山-PikaFolio.jpg"][transfer - 1]
                        );
                        json!({"id":"b","files":[{"id":"a","offset":0}]})
                    }
                    "transfers/b/files/a/chunks/0" => {
                        assert_eq!(hash, format!("{:x}", Sha256::digest(&body)));
                        match transfer {
                            1 => assert_eq!(body, data),
                            2 => assert_eq!(image::load_from_memory(&body).unwrap().width(), 2048),
                            _ => assert!(image::load_from_memory(&body).unwrap().width() > 2304),
                        }
                        json!(true)
                    }
                    _ => json!(1),
                };
                let payload = if path.ends_with("original") {
                    downloads += 1;
                    if downloads == 2 {
                        vec![]
                    } else {
                        data.clone()
                    }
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
        let second = QuickFile {
            id: "b".into(),
            ..item.clone()
        };
        let result = c.receive_batch(vec![item, second], dest.clone(), db.clone());
        let path = result[0].path.clone().unwrap();
        assert!(result[1].error.is_some());
        let retry = c.retry_failed(result, dest.clone(), db.clone());
        assert_eq!(retry.len(), 1);
        assert!(retry[0].error.is_none());
        let albums = db.collections().unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].name, "快传收件箱");
        assert!(Path::new(&path).starts_with(dir.path()));
        assert_eq!(
            db.search(SearchFilter {
                tags: vec![],
                min_rating: 0,
                flag: None,
                queued: None,
                format: String::new(),
                collection: Some(albums[0].id),
                keyword: String::new(),
                order: OrderBy::Date,
                descending: false,
                hide_rejected: false,
                camera: None,
                lens: None,
                media_kind: None
            })
            .unwrap()
            .len(),
            2
        );
        let uploads = [
            Delivery::Original,
            Delivery::Preview2048,
            Delivery::RenderedJpg,
        ]
        .into_iter()
        .map(|delivery| QuickUpload {
            filename: "山.png".into(),
            delivery,
            device_store: None,
            job: FrameJob {
                id: "p".into(),
                source: PhotoSource {
                    path: path.clone(),
                    edits: d::EditState::default().into(),
                },
                frame: Some(FrameSpec {
                    kind: FrameKind::Solid,
                    width_percent: 5.,
                    rgba: 0xffffffff,
                    bottom_ratio: 1.,
                    caption_enabled: false,
                }),
                caption: String::new(),
                watermark: String::new(),
                outside: false,
                style: None,
                filename: None,
                sequence: None,
            },
        })
        .collect();
        let rows = c.send_batch(uploads, dest, db.clone());
        for row in rows {
            assert_eq!(row.error, None)
        }
        assert_eq!(dir.path().read_dir().unwrap().count(), 2);
        let history = db.list_quick_history().unwrap();
        assert_eq!(history.len(), 7);
        assert_eq!(history[0].direction, "send");
        assert_eq!(history[4].status, "failed");
        server.join().unwrap();
    }
}
