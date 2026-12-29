//! 移动端使用统计状态机、离线队列与 HTTPS 上报客户端。
//! 与图库、偏好设置和诊断日志完全分离，仅本机工作线程持有凭证。
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const BUILD: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_ORIGIN: &str = "https://pika.forbettter.site";
const REVOKE: &str = "/v1/privacy/revocations";
const DELETE: &str = "/v1/privacy/deletions";
const REGISTER: &str = "/v1/privacy/scopes";
const COLLECT: &str = "/v1/collect/desktop";
const MAX_COUNTER: u32 = 1_000_000;
const MAX_DEVICE_LEN: usize = 64;
const MAX_OS_VERSION_LEN: usize = 32;
const DAY_MS: i64 = 86_400_000;
const BEIJING_OFFSET_MS: i64 = 8 * 3_600_000;
const MAX_REPLY_BYTES: u64 = 32 * 1024;

#[derive(
    Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "lowercase")]
pub enum UsageFeature {
    View,
    Rate,
    Crop,
    Tone,
    Export,
    Collage,
    Transfer,
}

const FEATURES: [UsageFeature; 7] = [
    UsageFeature::View,
    UsageFeature::Rate,
    UsageFeature::Crop,
    UsageFeature::Tone,
    UsageFeature::Export,
    UsageFeature::Collage,
    UsageFeature::Transfer,
];

const FRAMES: &[&str] = &[
    "none",
    "brand",
    "solid",
    "polaroid",
    "floating",
    "film-scan",
    "film",
    "poster",
    "fuji-recipe",
    "travel",
    "torn",
    "popout",
    "journey",
    "camera-flip",
    "mixed",
];

const LAYOUTS: &[&str] = &[
    "auto",
    "grid",
    "masonry",
    "strip",
    "freeform",
    "magazine",
    "backdrop-strip",
    "cinema-blend",
    "center-focus",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum UsagePlatform {
    Ios,
    Android,
}

impl UsagePlatform {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ios => "ios",
            Self::Android => "android",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct UsageStatus {
    pub available: bool,
    pub basic: bool,
    pub features: bool,
    pub can_delete: bool,
    pub revoking: bool,
    pub deleting: bool,
    pub pending: bool,
}

fn default_origin() -> &'static str {
    option_env!("PIKAFOLIO_USAGE_ORIGIN")
        .filter(|o| valid_https_origin(o))
        .unwrap_or(DEFAULT_ORIGIN)
}

fn valid_https_origin(origin: &str) -> bool {
    let Some(rest) = origin.strip_prefix("https://") else {
        return false;
    };
    !rest.is_empty()
        && !rest.contains('/')
        && !rest.contains('?')
        && !rest.contains('#')
        && !rest.chars().any(char::is_whitespace)
}

fn id() -> String {
    Uuid::new_v4().simple().to_string()
}

fn secret() -> String {
    id() + &id()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Howard Hinnant civil-from-days algorithm (days since 1970-01-01 -> (year, month, day)).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn beijing_day(ms: i64) -> String {
    let days = (ms + BEIJING_OFFSET_MS).div_euclid(DAY_MS);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn shift_beijing_day(ms: i64, delta_days: i64) -> String {
    let days = (ms + BEIJING_OFFSET_MS).div_euclid(DAY_MS) + delta_days;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn format_rfc3339_utc(ms: i64) -> String {
    let days = ms.div_euclid(DAY_MS);
    let rem = ms.rem_euclid(DAY_MS);
    let (y, m, d) = civil_from_days(days);
    let h = rem / 3_600_000;
    let min = (rem % 3_600_000) / 60_000;
    let s = (rem % 60_000) / 1000;
    let millis = rem % 1000;
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{millis:03}Z")
}

fn parse_rfc3339_utc_ms(value: &str) -> Option<i64> {
    let s = value.strip_suffix('Z')?;
    let (date_part, time_part) = s.split_once('T')?;
    let mut d_iter = date_part.split('-');
    let y: i64 = d_iter.next()?.parse().ok()?;
    let m: u32 = d_iter.next()?.parse().ok()?;
    let d: u32 = d_iter.next()?.parse().ok()?;
    if d_iter.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (hms, frac) = match time_part.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (time_part, None),
    };
    let mut t_iter = hms.split(':');
    let h: i64 = t_iter.next()?.parse().ok()?;
    let min: i64 = t_iter.next()?.parse().ok()?;
    let sec: i64 = t_iter.next()?.parse().ok()?;
    if t_iter.next().is_some() || h > 23 || min > 59 || sec > 59 {
        return None;
    }
    let millis: i64 = match frac {
        None => 0,
        Some(f) if !f.is_empty() && f.len() <= 9 && f.bytes().all(|b| b.is_ascii_digit()) => {
            let padded = format!("{f}000");
            padded[..3].parse().ok()?
        }
        Some(_) => return None,
    };
    let days = days_from_civil(y, m, d);
    Some(days * DAY_MS + h * 3_600_000 + min * 60_000 + sec * 1000 + millis)
}

fn normalize_frame(category: Option<&str>) -> &'static str {
    let raw = category.unwrap_or("unknown").trim();
    for &allowed in FRAMES {
        if raw.eq_ignore_ascii_case(allowed) {
            return allowed;
        }
    }
    match raw.to_ascii_lowercase().as_str() {
        "film_scan" | "filmscan" => "film-scan",
        "fuji_recipe" | "fujirecipe" => "fuji-recipe",
        "camera_flip" | "cameraflip" => "camera-flip",
        _ => "unknown",
    }
}

fn normalize_layout(category: Option<&str>) -> &'static str {
    let raw = category.unwrap_or("unknown").trim();
    for &allowed in LAYOUTS {
        if raw.eq_ignore_ascii_case(allowed) {
            return allowed;
        }
    }
    match raw.to_ascii_lowercase().as_str() {
        "h" | "v" | "horizontal" | "vertical" => "strip",
        "backdrop_strip" | "backdropstrip" => "backdrop-strip",
        "cinema_blend" | "cinemablend" => "cinema-blend",
        "center_focus" | "centerfocus" => "center-focus",
        _ => "unknown",
    }
}

fn sanitize_meta(raw: Option<&str>, max_utf16: usize) -> Option<String> {
    let raw = raw?;
    let mut cleaned = String::with_capacity(raw.len().min(max_utf16));
    let mut prev_space = false;
    for ch in raw.chars() {
        if matches!(ch, '\t' | '\n' | '\r') {
            if !prev_space {
                cleaned.push(' ');
                prev_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        if ch == ' ' {
            if !prev_space {
                cleaned.push(' ');
                prev_space = true;
            }
        } else {
            cleaned.push(ch);
            prev_space = false;
        }
    }
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut units = 0usize;
    for ch in trimmed.chars() {
        let len = ch.len_utf16();
        if units + len > max_utf16 {
            break;
        }
        out.push(ch);
        units += len;
    }
    let final_str = out.trim_end();
    (!final_str.is_empty()).then(|| final_str.to_owned())
}

#[derive(Clone, Default)]
struct DeviceMeta {
    device: Option<String>,
    os_version: Option<String>,
}

impl DeviceMeta {
    fn new(device: Option<String>, os_version: Option<String>) -> Self {
        Self {
            device: sanitize_meta(device.as_deref(), MAX_DEVICE_LEN),
            os_version: sanitize_meta(os_version.as_deref(), MAX_OS_VERSION_LEN),
        }
    }
}

enum Action {
    Status,
    Ready,
    Active,
    Configure {
        basic: bool,
        features: bool,
    },
    Delete,
    Mark {
        feature: UsageFeature,
        category: Option<String>,
    },
    Flush,
}

#[derive(Serialize, Deserialize)]
struct Keys {
    subject: String,
    manage: Option<String>,
    deletion: String,
    deleting: bool,
}

#[derive(Serialize, Deserialize)]
struct Event {
    event_id: String,
    ready: bool,
    at: String,
    build: String,
    platform: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    os_version: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    day: String,
    build: String,
    platform: String,
    rev: u64,
    sent: u64,
    counts: BTreeMap<UsageFeature, u32>,
    frame: BTreeMap<String, u32>,
    layout: BTreeMap<String, u32>,
}

impl Snapshot {
    fn increment(&mut self, feature: UsageFeature, category: Option<&str>) {
        let Some(n) = self.counts.get_mut(&feature) else {
            return;
        };
        if *n >= MAX_COUNTER {
            return;
        }
        *n += 1;
        self.rev += 1;
        match feature {
            UsageFeature::Export => {
                let key = normalize_frame(category);
                *self.frame.entry(key.to_owned()).or_default() += 1;
            }
            UsageFeature::Collage => {
                let key = normalize_layout(category);
                *self.layout.entry(key.to_owned()).or_default() += 1;
            }
            _ => {}
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Grant {
    epoch: u64,
    write: String,
    registered: bool,
    events: Vec<Event>,
}

impl Grant {
    fn new(epoch: u64) -> Self {
        Self {
            epoch,
            write: secret(),
            registered: false,
            events: vec![],
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Current {
    keys: Keys,
    first_day: String,
    features: bool,
    grant: Grant,
    // 开启功能前尚未收到确认的基础事件仍用旧的基础授权发送，不能补造上一天的功能分母。
    prior: Option<Grant>,
    snapshots: Vec<Snapshot>,
    last_active: Option<(String, String, String)>,
}

impl Current {
    fn new(now: i64, features: bool) -> Self {
        Self {
            keys: Keys {
                subject: id(),
                manage: Some(secret()),
                deletion: secret(),
                deleting: false,
            },
            first_day: beijing_day(now),
            features,
            grant: Grant::new(1),
            prior: None,
            snapshots: vec![],
            last_active: None,
        }
    }

    fn rotate(&mut self, features: bool) {
        let next = Grant::new(self.grant.epoch + 1);
        let mut old = std::mem::replace(&mut self.grant, next);
        if features {
            self.prior = (!old.events.is_empty()).then_some(old);
        } else {
            if let Some(mut prior) = self.prior.take() {
                self.grant.events.append(&mut prior.events);
            }
            self.grant.events.append(&mut old.events);
            self.snapshots.clear();
        }
        self.features = features;
        self.last_active = None;
    }

    fn snapshot(&mut self, day: String, platform: &str) -> &mut Snapshot {
        let index = self
            .snapshots
            .iter()
            .position(|s| s.day == day && s.platform == platform && s.build == BUILD)
            .unwrap_or_else(|| {
                self.snapshots.push(Snapshot {
                    day,
                    build: BUILD.into(),
                    platform: platform.into(),
                    rev: 1,
                    sent: 0,
                    counts: FEATURES.into_iter().map(|key| (key, 0)).collect(),
                    frame: BTreeMap::new(),
                    layout: BTreeMap::new(),
                });
                self.snapshots.len() - 1
            });
        &mut self.snapshots[index]
    }

    fn activity(&mut self, now: i64, platform: &str, ready: bool, meta: &DeviceMeta) -> bool {
        let day = beijing_day(now);
        let key = (day.clone(), BUILD.into(), platform.into());
        if !ready && self.last_active.as_ref() == Some(&key) {
            return false;
        }
        self.last_active = Some(key);
        if day < self.first_day {
            self.first_day = day.clone();
        }
        if self.features {
            self.snapshot(day, platform);
        }
        self.grant.events.push(Event {
            event_id: id(),
            ready,
            at: format_rfc3339_utc(now),
            build: BUILD.into(),
            platform: platform.into(),
            device: meta.device.clone(),
            os_version: meta.os_version.clone(),
        });
        true
    }

    fn prune(&mut self, now: i64) -> bool {
        let cutoff = shift_beijing_day(now, -6);
        let size = self.snapshots.len() + self.grant.events.len();
        self.snapshots.retain(|s| s.day >= cutoff);
        self.grant
            .events
            .retain(|e| parse_rfc3339_utc_ms(&e.at).is_some_and(|at| beijing_day(at) >= cutoff));
        let mut changed = self.snapshots.len() + self.grant.events.len() != size;
        if let Some(prior) = &mut self.prior {
            let old = prior.events.len();
            prior.events.retain(|e| {
                parse_rfc3339_utc_ms(&e.at).is_some_and(|at| beijing_day(at) >= cutoff)
            });
            changed |= old != prior.events.len();
            if prior.events.is_empty() {
                self.prior = None;
            }
        }
        changed
    }
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    current: Option<Current>,
    retired: Vec<Keys>,
    #[serde(skip)]
    ready: bool,
}

// 仅从固定字段构造网络包，磁盘状态与外部调用参数都不直接序列化上报。
struct Job {
    route: &'static str,
    bearer: String,
    body: Value,
}

impl State {
    fn status(&self, available: bool) -> UsageStatus {
        let deleting = self.retired.iter().any(|k| k.deleting);
        let revoking = self.retired.iter().any(|k| k.manage.is_some());
        let pending = deleting
            || revoking
            || self.current.as_ref().is_some_and(|c| {
                c.prior.is_some()
                    || !c.grant.registered
                    || !c.grant.events.is_empty()
                    || c.snapshots.iter().any(|s| s.rev > s.sent)
            });
        UsageStatus {
            available,
            basic: self.current.is_some(),
            features: self.current.as_ref().is_some_and(|c| c.features),
            can_delete: self.current.is_some() || self.retired.iter().any(|k| !k.deleting),
            revoking,
            deleting,
            pending,
        }
    }

    fn apply(&mut self, action: Action, now: i64, platform: &str, meta: &DeviceMeta) -> bool {
        match action {
            Action::Status | Action::Flush => false,
            Action::Ready if self.ready => false,
            Action::Ready => {
                self.ready = true;
                self.current
                    .as_mut()
                    .is_some_and(|c| c.activity(now, platform, true, meta))
            }
            Action::Active => self
                .current
                .as_mut()
                .is_some_and(|c| c.activity(now, platform, false, meta)),
            Action::Configure { basic: false, .. } | Action::Delete => {
                if let Some(current) = self.current.take() {
                    self.retired.push(current.keys);
                }
                if matches!(action, Action::Delete) {
                    for k in &mut self.retired {
                        k.deleting = true;
                    }
                }
                !self.retired.is_empty()
            }
            Action::Configure {
                basic: true,
                features,
            } => {
                match &mut self.current {
                    Some(c) if c.features == features => return false,
                    Some(c) => c.rotate(features),
                    None => self.current = Some(Current::new(now, features)),
                }
                // 运行中首次同意不补发 app_ready，只记本次前台活跃。
                self.ready = true;
                self.current
                    .as_mut()
                    .unwrap()
                    .activity(now, platform, false, meta)
            }
            Action::Mark { feature, category } => {
                let Some(c) = self.current.as_mut().filter(|c| c.features) else {
                    return false;
                };
                c.snapshot(beijing_day(now), platform)
                    .increment(feature, category.as_deref());
                true
            }
        }
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut tmp = tempfile::NamedTempFile::new_in(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
        )?;
        tmp.write_all(&serde_json::to_vec(self)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    fn read(path: &Path) -> std::io::Result<Self> {
        match fs::read(path) {
            Ok(data) => Ok(serde_json::from_slice(&data).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    fn next(&self) -> Option<Job> {
        for k in &self.retired {
            if let Some(manage) = &k.manage {
                return Some(Job {
                    route: REVOKE,
                    bearer: manage.clone(),
                    body: json!({
                        "domain": "desktop",
                        "subject": k.subject,
                        "deletion": k.deletion,
                    }),
                });
            }
            if k.deleting {
                return Some(Job {
                    route: DELETE,
                    bearer: k.deletion.clone(),
                    body: json!({
                        "domain": "desktop",
                        "subject": k.subject,
                    }),
                });
            }
        }
        let c = self.current.as_ref()?;
        let g = c.prior.as_ref().unwrap_or(&c.grant);
        let features = c.features && c.prior.is_none();
        let subject = &c.keys.subject;
        if !g.registered {
            return Some(Job {
                route: REGISTER,
                bearer: c.keys.manage.clone()?,
                body: json!({
                    "domain": "desktop",
                    "subject": subject,
                    "epoch": g.epoch,
                    "features": features,
                    "write": g.write,
                    "deletion": c.keys.deletion,
                    "version": 1,
                }),
            });
        }
        let mut items: Vec<Value> = g
            .events
            .iter()
            .take(64)
            .map(|e| {
                let mut obj = serde_json::Map::new();
                obj.insert(
                    "kind".into(),
                    json!(if e.ready {
                        "app_ready"
                    } else {
                        "foreground_active"
                    }),
                );
                obj.insert("event_id".into(), json!(e.event_id));
                obj.insert("install_id".into(), json!(subject));
                obj.insert("first_day".into(), json!(c.first_day));
                obj.insert("occurred_at".into(), json!(e.at));
                obj.insert("platform".into(), json!(e.platform));
                obj.insert("build".into(), json!(e.build));
                if let Some(device) = &e.device {
                    obj.insert("device".into(), json!(device));
                }
                if let Some(os_version) = &e.os_version {
                    obj.insert("os_version".into(), json!(os_version));
                }
                Value::Object(obj)
            })
            .collect();
        if features {
            for s in c
                .snapshots
                .iter()
                .filter(|s| s.rev > s.sent)
                .take(64 - items.len())
            {
                items.push(json!({
                    "kind": "feature_day",
                    "install_id": subject,
                    "day": s.day,
                    "platform": s.platform,
                    "build": s.build,
                    "rule_version": 1,
                    "rev": s.rev,
                    "counts": s.counts,
                    "frame": s.frame,
                    "layout": s.layout,
                }));
            }
        }
        (!items.is_empty()).then(|| Job {
            route: COLLECT,
            bearer: g.write.clone(),
            body: json!({
                "schema_version": 1,
                "items": items,
            }),
        })
    }

    fn confirm(&mut self, job: &Job, reply: Value) -> bool {
        let ok = reply["status"].as_str();
        if job.route == REVOKE && ok == Some("revoked") {
            if let Some(k) = self
                .retired
                .iter_mut()
                .find(|k| k.subject == job.body["subject"])
            {
                k.manage = None;
            }
            return true;
        }
        if job.route == DELETE && ok == Some("deleted") {
            self.retired.retain(|k| k.subject != job.body["subject"]);
            return true;
        }
        let Some(c) = &mut self.current else {
            return false;
        };
        let g = c.prior.as_mut().unwrap_or(&mut c.grant);
        if job.route == REGISTER
            && ok == Some("accepted")
            && reply["epoch"] == g.epoch
            && job.body["write"] == g.write
        {
            g.registered = true;
            return true;
        }
        if job.route != COLLECT || g.write != job.bearer {
            return false;
        }
        if reply["error"] == "invalid_credential" {
            g.registered = false;
            return false;
        }
        let Some(results) = reply["results"].as_array() else {
            return false;
        };
        let Some(items) = job.body["items"].as_array() else {
            return false;
        };
        if results.len() != items.len() {
            return false;
        }
        let mut complete = true;
        for (item, result) in items.iter().zip(results) {
            match result["status"].as_str() {
                Some("accepted" | "duplicate" | "stale" | "rejected") => (),
                _ => {
                    complete = false;
                    continue;
                }
            }
            if item["kind"] == "feature_day" {
                if let Some(s) = c.snapshots.iter_mut().find(|s| {
                    s.day == item["day"]
                        && s.build == item["build"]
                        && s.platform == item["platform"]
                }) {
                    let rev = item["rev"].as_u64().unwrap_or(0);
                    if rev > s.sent {
                        s.sent = rev;
                    }
                }
            } else {
                g.events.retain(|e| e.event_id != item["event_id"]);
            }
        }
        if c.prior.as_ref().is_some_and(|p| p.events.is_empty()) {
            c.prior = None;
        }
        complete
    }
}

fn post(agent: &ureq::Agent, origin: &str, job: &Job) -> Option<Value> {
    let url = format!("{origin}{}", job.route);
    let body = serde_json::to_vec(&job.body).ok()?;
    let mut response = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", job.bearer))
        .send(body.as_slice())
        .ok()?;
    let status = response.status().as_u16();
    if status == 401 && job.route == COLLECT {
        return Some(json!({ "error": "invalid_credential" }));
    }
    if !(200..300).contains(&status) {
        return None;
    }
    let data = response
        .body_mut()
        .with_config()
        .limit(MAX_REPLY_BYTES)
        .read_to_vec()
        .ok()?;
    serde_json::from_slice(&data).ok()
}

struct Inner {
    state: State,
    path: PathBuf,
    platform: &'static str,
    meta: DeviceMeta,
    due: Instant,
    delay_secs: u64,
    shutdown: bool,
}

fn worker_loop(shared: Arc<(Mutex<Inner>, Condvar)>, origin: String) {
    // 移动端与 Android NDK 交叉编译固定使用 ring 加密后端，避免引入 aws-lc-sys/CMake 依赖。
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();

    loop {
        let next_job = {
            let (lock, cvar) = &*shared;
            let mut inner = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            loop {
                if inner.shutdown {
                    return;
                }
                if inner
                    .state
                    .current
                    .as_mut()
                    .is_some_and(|c| c.prune(now_ms()))
                {
                    let _ = inner.state.save(&inner.path);
                }
                let now = Instant::now();
                if now >= inner.due {
                    if let Some(job) = inner.state.next() {
                        break job;
                    }
                }
                let wait = if inner.state.next().is_some() {
                    inner
                        .due
                        .saturating_duration_since(now)
                        .min(Duration::from_secs(60))
                } else {
                    Duration::from_secs(60)
                };
                let (guard, _) = match cvar.wait_timeout(inner, wait) {
                    Ok(res) => res,
                    Err(_) => return,
                };
                inner = guard;
            }
        };

        // 在锁外执行网络请求，避免弱网或超时阻塞 UI 线程的状态查询与开关操作。
        let reply = post(&agent, &origin, &next_job);

        let (lock, _) = &*shared;
        let mut inner = match lock.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let ok = reply.is_some_and(|value| inner.state.confirm(&next_job, value));
        let _ = inner.state.save(&inner.path);
        if ok {
            inner.delay_secs = 5;
            inner.due = Instant::now();
        } else {
            let delay = inner.delay_secs;
            inner.due = Instant::now() + Duration::from_secs(delay);
            inner.delay_secs = (delay * 2).min(600);
        }
    }
}

#[derive(uniffi::Object)]
pub struct UsageHandle {
    shared: Arc<(Mutex<Inner>, Condvar)>,
}

impl Drop for UsageHandle {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut inner) = lock.lock() {
            inner.shutdown = true;
            cvar.notify_all();
        }
    }
}

impl UsageHandle {
    fn spawn(
        storage_path: String,
        platform: UsagePlatform,
        meta: DeviceMeta,
        origin: String,
    ) -> Result<Arc<Self>, CoreError> {
        if storage_path.trim().is_empty() {
            return Err(CoreError::Invalid {
                detail: "统计存储路径无效".into(),
            });
        }
        let path = PathBuf::from(storage_path);
        let state = State::read(&path).map_err(|_| CoreError::Io {
            detail: "无法读取统计配置".into(),
        })?;
        let shared = Arc::new((
            Mutex::new(Inner {
                state,
                path,
                platform: platform.as_str(),
                meta,
                due: Instant::now(),
                delay_secs: 5,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("pika-usage".into())
            .spawn(move || worker_loop(worker_shared, origin))
            .map_err(|e| CoreError::Io {
                detail: e.to_string(),
            })?;
        Ok(Arc::new(Self { shared }))
    }

    fn request(&self, action: Action) -> Result<UsageStatus, CoreError> {
        let wake = matches!(
            action,
            Action::Configure { .. }
                | Action::Delete
                | Action::Ready
                | Action::Active
                | Action::Flush
        );
        let (lock, cvar) = &*self.shared;
        let mut inner = lock.lock().map_err(|_| CoreError::Io {
            detail: "统计服务暂不可用".into(),
        })?;
        let platform = inner.platform;
        let meta = inner.meta.clone();
        let changed = inner.state.apply(action, now_ms(), platform, &meta);
        if changed {
            inner.state.save(&inner.path).map_err(|_| CoreError::Io {
                detail: "无法保存统计选择，请检查磁盘写入权限".into(),
            })?;
        }
        let status = inner.state.status(true);
        if wake || changed {
            if wake {
                inner.delay_secs = 5;
                inner.due = Instant::now();
            }
            cvar.notify_one();
        }
        Ok(status)
    }
}

#[uniffi::export]
impl UsageHandle {
    #[uniffi::constructor]
    pub fn new(
        storage_path: String,
        platform: UsagePlatform,
        device: Option<String>,
        os_version: Option<String>,
    ) -> Result<Arc<Self>, CoreError> {
        Self::spawn(
            storage_path,
            platform,
            DeviceMeta::new(device, os_version),
            default_origin().to_owned(),
        )
    }

    pub fn status(&self) -> Result<UsageStatus, CoreError> {
        self.request(Action::Status)
    }

    pub fn mark_ready(&self) -> Result<UsageStatus, CoreError> {
        self.request(Action::Ready)
    }

    pub fn mark_active(&self) -> Result<UsageStatus, CoreError> {
        self.request(Action::Active)
    }

    pub fn configure(&self, basic: bool, features: bool) -> Result<UsageStatus, CoreError> {
        self.request(Action::Configure { basic, features })
    }

    pub fn request_delete(&self) -> Result<UsageStatus, CoreError> {
        self.request(Action::Delete)
    }

    pub fn mark_feature(
        &self,
        feature: UsageFeature,
        category: Option<String>,
    ) -> Result<UsageStatus, CoreError> {
        self.request(Action::Mark { feature, category })
    }

    pub fn flush(&self) {
        let _ = self.request(Action::Flush);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    fn at_utc(y: i64, m: u32, d: u32, h: i64, min: i64, s: i64) -> i64 {
        days_from_civil(y, m, d) * DAY_MS + h * 3_600_000 + min * 60_000 + s * 1000
    }

    fn accept(s: &mut State) -> Value {
        let job = s.next().unwrap();
        let reply = match job.route {
            REGISTER => json!({ "status": "accepted", "epoch": job.body["epoch"] }),
            REVOKE => json!({ "status": "revoked" }),
            DELETE => json!({ "status": "deleted" }),
            COLLECT => json!({
                "results": vec![
                    json!({ "status": "accepted" });
                    job.body["items"].as_array().unwrap().len()
                ]
            }),
            _ => unreachable!(),
        };
        assert!(s.confirm(&job, reply));
        job.body
    }

    #[test]
    fn beijing_day_and_rfc3339_roundtrip() {
        // 2026-12-27T15:59:59Z -> Beijing 2026-12-27 23:59:59
        let t1 = at_utc(2026, 12, 27, 15, 59, 59);
        assert_eq!(beijing_day(t1), "2026-12-27");
        assert_eq!(format_rfc3339_utc(t1), "2026-12-27T15:59:59.000Z");
        assert_eq!(parse_rfc3339_utc_ms("2026-12-27T15:59:59.000Z"), Some(t1));

        // 2026-12-27T16:00:00Z -> Beijing 2026-12-28 00:00:00
        let t2 = at_utc(2026, 12, 27, 16, 0, 0);
        assert_eq!(beijing_day(t2), "2026-12-28");
        assert_eq!(shift_beijing_day(t2, -6), "2026-12-22");

        // Leap day 2024-02-29
        let leap = at_utc(2024, 2, 29, 0, 0, 0);
        assert_eq!(beijing_day(leap), "2024-02-29");
        assert_eq!(format_rfc3339_utc(leap), "2024-02-29T00:00:00.000Z");
        assert_eq!(parse_rfc3339_utc_ms("2024-02-29T00:00:00.000Z"), Some(leap));
    }

    #[test]
    fn sanitize_device_and_os_metadata() {
        assert_eq!(
            sanitize_meta(Some("  iPhone17,1 \n\t"), MAX_DEVICE_LEN),
            Some("iPhone17,1".into())
        );
        assert_eq!(
            sanitize_meta(Some("Xiaomi\x00 14\x1f  Ultra\x7f"), MAX_DEVICE_LEN),
            Some("Xiaomi 14 Ultra".into())
        );
        assert_eq!(sanitize_meta(Some(" \x00\x07\n "), MAX_DEVICE_LEN), None);
        let long_device = "A".repeat(80);
        assert_eq!(
            sanitize_meta(Some(&long_device), MAX_DEVICE_LEN)
                .unwrap()
                .len(),
            64
        );
        let long_os = "Android ".to_owned() + &"9".repeat(40);
        assert_eq!(
            sanitize_meta(Some(&long_os), MAX_OS_VERSION_LEN)
                .unwrap()
                .len(),
            32
        );
    }

    #[test]
    fn default_off_no_ids_no_queue_or_upload() {
        let mut s = State::default();
        let now = at_utc(2026, 12, 27, 15, 59, 59);
        let meta = DeviceMeta::new(Some("iPhone17,1".into()), Some("iOS 18.2".into()));
        for action in [
            Action::Ready,
            Action::Active,
            Action::Mark {
                feature: UsageFeature::Rate,
                category: None,
            },
            Action::Delete,
        ] {
            assert!(!s.apply(action, now, "ios", &meta));
        }
        assert!(s.next().is_none());
        let st = s.status(true);
        assert!(!st.basic && !st.features && !st.can_delete && !st.pending);
        assert_eq!(
            serde_json::to_value(s).unwrap(),
            json!({ "current": null, "retired": [] })
        );
    }

    #[test]
    fn readiness_dedup_and_mid_session_consent() {
        let mut s = State::default();
        let t = at_utc(2026, 12, 27, 15, 59, 59);
        let meta = DeviceMeta::new(Some("iPhone17,1".into()), Some("iOS 18.2".into()));
        assert!(s.apply(
            Action::Configure {
                basic: true,
                features: false,
            },
            t,
            "ios",
            &meta,
        ));
        assert!(!s.apply(
            Action::Mark {
                feature: UsageFeature::Rate,
                category: None,
            },
            t,
            "ios",
            &meta,
        ));
        assert!(!s.apply(Action::Ready, t, "ios", &meta));
        let reg = accept(&mut s);
        assert_eq!(reg["domain"], "desktop");
        assert_eq!(reg["features"], false);
        assert_eq!(reg["version"], 1);
        let batch = accept(&mut s);
        assert_eq!(batch["schema_version"], 1);
        assert_eq!(batch["items"].as_array().unwrap().len(), 1);
        assert_eq!(batch["items"][0]["kind"], "foreground_active");
        assert_eq!(batch["items"][0]["platform"], "ios");
        assert_eq!(batch["items"][0]["build"], "1.0.0");
        assert_eq!(batch["items"][0]["device"], "iPhone17,1");
        assert_eq!(batch["items"][0]["os_version"], "iOS 18.2");

        // 模拟冷重启：反序列化后 ready 重置为 false
        let mut s: State = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert!(s.apply(Action::Ready, t, "ios", &meta));
        assert!(!s.apply(Action::Ready, t, "ios", &meta));
        assert!(!s.apply(Action::Active, t, "ios", &meta));
        // 跨越北京时间午夜后允许再次记录 foreground_active
        assert!(s.apply(Action::Active, t + 1000, "ios", &meta));
        let batch = accept(&mut s);
        assert_eq!(batch["items"][0]["kind"], "app_ready");
        assert_eq!(batch["items"][0]["device"], "iPhone17,1");
        assert_eq!(batch["items"][0]["os_version"], "iOS 18.2");
        assert_eq!(batch["items"][1]["kind"], "foreground_active");
        assert_eq!(batch["items"][1]["first_day"], "2026-12-27");
        assert_eq!(batch["items"][1]["device"], "iPhone17,1");
        assert_eq!(batch["items"][1]["os_version"], "iOS 18.2");
        assert!(s.next().is_none());
    }

    #[test]
    fn scope_rotation_keeps_prior_basic_and_only_7_mobile_features() {
        let mut s = State::default();
        let t = at_utc(2026, 12, 27, 15, 59, 59);
        let meta = DeviceMeta::new(Some("Xiaomi 14 Ultra".into()), Some("Android 15".into()));
        s.apply(
            Action::Configure {
                basic: true,
                features: false,
            },
            t,
            "android",
            &meta,
        );
        s.apply(
            Action::Configure {
                basic: true,
                features: true,
            },
            t + 1000,
            "android",
            &meta,
        );
        let basic_reg = accept(&mut s);
        assert_eq!(basic_reg["features"], false);
        assert_eq!(basic_reg["epoch"], 1);
        // 先发旧基础授权的 pending 事件
        let prior_batch = accept(&mut s);
        assert_eq!(prior_batch["items"].as_array().unwrap().len(), 1);
        assert_eq!(prior_batch["items"][0]["kind"], "foreground_active");
        assert_eq!(prior_batch["items"][0]["device"], "Xiaomi 14 Ultra");
        assert_eq!(prior_batch["items"][0]["os_version"], "Android 15");

        // 再注册新的功能授权，write 必须轮换
        let feat_reg = accept(&mut s);
        assert_eq!(feat_reg["features"], true);
        assert_eq!(feat_reg["epoch"], 2);
        assert_ne!(basic_reg["write"], feat_reg["write"]);

        let feat_batch = accept(&mut s);
        let snap = &feat_batch["items"][1];
        assert_eq!(snap["kind"], "feature_day");
        assert_eq!(snap["day"], "2026-12-28");
        assert_eq!(snap["platform"], "android");
        assert_eq!(snap["rule_version"], 1);
        assert!(snap.get("device").is_none());
        assert!(snap.get("os_version").is_none());
        let counts = snap["counts"].as_object().unwrap();
        assert_eq!(counts.len(), 7);
        for key in [
            "view", "rate", "crop", "tone", "export", "collage", "transfer",
        ] {
            assert_eq!(counts[key], 0);
        }
        for forbidden in ["mask", "retouch", "remove", "assistant"] {
            assert!(!counts.contains_key(forbidden));
        }
    }

    #[test]
    fn late_response_and_private_category_sanitization() {
        let mut s = State::default();
        let t = at_utc(2026, 12, 28, 4, 0, 0);
        let meta = DeviceMeta::default();
        s.apply(
            Action::Configure {
                basic: true,
                features: true,
            },
            t,
            "ios",
            &meta,
        );
        accept(&mut s);
        let inflight = s.next().unwrap();
        // 空设备信息不得附带 device / os_version 字段
        assert!(inflight.body["items"][0].get("device").is_none());
        assert!(inflight.body["items"][0].get("os_version").is_none());

        // 在途期间发生全部 7 项功能计数，传入含路径/隐私的 category 必须归为 unknown
        for f in FEATURES {
            s.apply(
                Action::Mark {
                    feature: f,
                    category: Some("/Users/secret/IMG_0001.DNG".into()),
                },
                t,
                "ios",
                &meta,
            );
        }
        // 合法别名归一测试
        s.apply(
            Action::Mark {
                feature: UsageFeature::Export,
                category: Some("film_scan".into()),
            },
            t,
            "ios",
            &meta,
        );
        s.apply(
            Action::Mark {
                feature: UsageFeature::Collage,
                category: Some("horizontal".into()),
            },
            t,
            "ios",
            &meta,
        );
        s.apply(
            Action::Mark {
                feature: UsageFeature::Collage,
                category: Some("backdropStrip".into()),
            },
            t,
            "ios",
            &meta,
        );

        assert!(s.confirm(
            &inflight,
            json!({ "results": [{ "status": "accepted" }, { "status": "duplicate" }] })
        ));

        let next = accept(&mut s);
        let raw = next.to_string();
        assert!(!raw.contains("secret"));
        assert!(!raw.contains("IMG_0001"));
        let item = &next["items"][0];
        assert_eq!(item["rev"], 11);
        assert_eq!(item["counts"]["export"], 2);
        assert_eq!(item["counts"]["collage"], 3);
        assert_eq!(item["frame"], json!({ "film-scan": 1, "unknown": 1 }));
        assert_eq!(
            item["layout"],
            json!({ "backdrop-strip": 1, "strip": 1, "unknown": 1 })
        );
        assert!(s.next().is_none());
    }

    #[test]
    fn offline_pruning_revoke_delete_and_http_protocol_mock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");

        // 1. 6 天裁剪与持久化的状态机验证
        let mut s = State::read(&path).unwrap();
        assert!(!path.exists());
        let base = at_utc(2026, 12, 20, 4, 0, 0);
        let meta = DeviceMeta::new(Some("iPhone17,1".into()), Some("iOS 18.2".into()));
        s.apply(
            Action::Configure {
                basic: true,
                features: true,
            },
            base,
            "ios",
            &meta,
        );
        let first_subject = s.next().unwrap().body["subject"].clone();
        for i in 1..=8 {
            s.apply(Action::Active, base + i * DAY_MS, "ios", &meta);
        }
        s.save(&path).unwrap();
        let mut s = State::read(&path).unwrap();
        let c = s.current.as_mut().unwrap();
        assert!(c.prune(base + 8 * DAY_MS));
        assert_eq!(c.grant.events.len(), 7);
        assert_eq!(c.snapshots.len(), 7);

        // 2. 撤回后无法重放旧数据，再删除后清空 retired，重新开启生成新 subject
        s.apply(
            Action::Configure {
                basic: false,
                features: false,
            },
            base + 8 * DAY_MS,
            "ios",
            &meta,
        );
        s.save(&path).unwrap();
        let mut s = State::read(&path).unwrap();
        assert!(s.current.is_none());
        let rev_job = s.next().unwrap();
        assert_eq!(rev_job.route, REVOKE);
        accept(&mut s);
        assert!(s.next().is_none());
        assert!(s.status(true).can_delete);

        s.apply(Action::Delete, base + 8 * DAY_MS, "ios", &meta);
        let del_job = s.next().unwrap();
        assert_eq!(del_job.route, DELETE);
        accept(&mut s);
        assert!(!s.status(true).can_delete);

        s.apply(
            Action::Configure {
                basic: true,
                features: false,
            },
            base + 8 * DAY_MS,
            "ios",
            &meta,
        );
        let new_reg = accept(&mut s);
        assert_ne!(first_subject, new_reg["subject"]);

        // 3. 本地模拟 HTTP 服务器验证完整协议头、无 Origin、401 重新注册、撤回与删除
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let origin = format!("http://127.0.0.1:{port}");
        let server = thread::spawn(move || {
            let mut seen_routes = Vec::new();
            let mut collect_attempts = 0;
            let mut subject = String::new();
            let mut manage = String::new();
            let mut deletion = String::new();
            let mut writer = String::new();

            while seen_routes.last().map(String::as_str) != Some(DELETE) {
                let (mut sock, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&sock);
                let mut first_line = String::new();
                reader.read_line(&mut first_line).unwrap();
                let mut parts = first_line.split_whitespace();
                assert_eq!(parts.next().unwrap(), "POST");
                let route = parts.next().unwrap().to_owned();

                let mut content_length = 0usize;
                let mut auth = String::new();
                let mut content_type = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    assert!(!lower.starts_with("origin:"), "不得携带 Origin 请求头");
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        content_length = v.trim().parse().unwrap();
                    } else if let Some(v) = line
                        .split_once(':')
                        .filter(|(k, _)| k.eq_ignore_ascii_case("authorization"))
                        .map(|(_, v)| v.trim())
                    {
                        auth = v.to_owned();
                    } else if let Some(v) = lower.strip_prefix("content-type:") {
                        content_type = v.trim().to_owned();
                    }
                }
                assert!(content_type.starts_with("application/json"));
                let bearer = auth.strip_prefix("Bearer ").unwrap().to_owned();
                let mut buf = vec![0u8; content_length];
                reader.read_exact(&mut buf).unwrap();
                let body: Value = serde_json::from_slice(&buf).unwrap();

                let (status_line, reply) = match route.as_str() {
                    REGISTER => {
                        assert_eq!(body["domain"], "desktop");
                        assert_eq!(body["version"], 1);
                        subject = body["subject"].as_str().unwrap().to_owned();
                        manage = bearer;
                        deletion = body["deletion"].as_str().unwrap().to_owned();
                        writer = body["write"].as_str().unwrap().to_owned();
                        (
                            "200 OK",
                            json!({ "status": "accepted", "epoch": body["epoch"] }),
                        )
                    }
                    COLLECT => {
                        assert_eq!(bearer, writer);
                        assert_eq!(body["schema_version"], 1);
                        collect_attempts += 1;
                        if collect_attempts == 1 {
                            // 第一次故意返回 401 验证自动重新注册 scope
                            ("401 Unauthorized", json!({ "error": "invalid_credential" }))
                        } else {
                            let items = body["items"].as_array().unwrap();
                            for item in items {
                                assert_eq!(item["install_id"], subject);
                                assert_eq!(item["platform"], "ios");
                                assert_eq!(item["build"], "1.0.0");
                                if item["kind"] == "feature_day" {
                                    assert!(item.get("device").is_none());
                                    assert!(item.get("os_version").is_none());
                                } else {
                                    assert_eq!(item["device"], "iPhone17,1");
                                    assert_eq!(item["os_version"], "iOS 18.2");
                                }
                            }
                            (
                                "200 OK",
                                json!({ "results": vec![json!({ "status": "accepted" }); items.len()] }),
                            )
                        }
                    }
                    REVOKE => {
                        assert_eq!(bearer, manage);
                        assert_eq!(body["domain"], "desktop");
                        assert_eq!(body["subject"], subject);
                        assert_eq!(body["deletion"], deletion);
                        ("200 OK", json!({ "status": "revoked" }))
                    }
                    DELETE => {
                        assert_eq!(bearer, deletion);
                        assert_eq!(body["domain"], "desktop");
                        assert_eq!(body["subject"], subject);
                        ("200 OK", json!({ "status": "deleted" }))
                    }
                    other => panic!("unexpected route: {other}"),
                };
                seen_routes.push(route);
                let payload = reply.to_string();
                write!(
                    sock,
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                )
                .unwrap();
            }
            seen_routes
        });

        let live_path = dir.path().join("live-usage.json");
        let handle = UsageHandle::spawn(
            live_path.to_string_lossy().into_owned(),
            UsagePlatform::Ios,
            DeviceMeta::new(Some("iPhone17,1\x00".into()), Some("  iOS 18.2\n".into())),
            origin,
        )
        .unwrap();
        let st = handle.configure(true, true).unwrap();
        assert!(st.basic && st.features);
        handle
            .mark_feature(UsageFeature::Export, Some("brand".into()))
            .unwrap();
        handle.flush();

        // 等待注册 -> 401 -> 补注册 -> 采集确认
        let deadline = Instant::now() + Duration::from_secs(12);
        while handle.status().unwrap().pending {
            assert!(Instant::now() < deadline, "等待上报确认超时");
            handle.flush();
            thread::sleep(Duration::from_millis(50));
        }

        // 请求删除：先撤回再删除
        let st = handle.request_delete().unwrap();
        assert!(!st.basic && st.deleting);
        let deadline = Instant::now() + Duration::from_secs(8);
        while handle.status().unwrap().pending {
            assert!(Instant::now() < deadline, "等待删除确认超时");
            thread::sleep(Duration::from_millis(50));
        }
        let final_st = handle.status().unwrap();
        assert!(
            !final_st.basic && !final_st.can_delete && !final_st.deleting && !final_st.revoking
        );
        drop(handle);

        let routes = server.join().unwrap();
        assert!(routes.contains(&REGISTER.to_owned()));
        assert!(routes.contains(&COLLECT.to_owned()));
        assert!(routes.contains(&REVOKE.to_owned()));
        assert_eq!(routes.last().map(String::as_str), Some(DELETE));
    }
}
