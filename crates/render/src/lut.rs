//! 轻量 3D LUT（`.cube`）解析、缓存与 9 项基础光影/色彩调整。
use image::RgbaImage;
use pika_domain::{ColorAdjust, PikaError, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

/// 单个 `.cube` 文件最大 20 MiB（65³×3 文本约 8–10 MB）。
pub const MAX_LUT_BYTES: u64 = 20 * 1024 * 1024;
pub const MIN_LUT_SIZE: usize = 2;
pub const MAX_LUT_SIZE: usize = 65;

#[derive(Debug, Clone, PartialEq)]
pub struct CubeLut {
    pub title: String,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    /// 按 R 最快、G 次之、B 最慢顺序存储的扁平 RGB 表（长度 `size^3 * 3`）。
    pub table: Vec<f32>,
}

impl CubeLut {
    #[inline]
    pub fn sample(&self, r: f32, g: f32, b: f32) -> [f32; 3] {
        let n = self.size;
        let max_i = (n - 1) as f32;
        let norm = |v: f32, lo: f32, hi: f32| -> f32 {
            let span = (hi - lo).max(1e-6);
            ((v - lo) / span).clamp(0.0, 1.0) * max_i
        };
        let rf = norm(r, self.domain_min[0], self.domain_max[0]);
        let gf = norm(g, self.domain_min[1], self.domain_max[1]);
        let bf = norm(b, self.domain_min[2], self.domain_max[2]);

        let r0 = (rf.floor() as usize).min(n - 1);
        let g0 = (gf.floor() as usize).min(n - 1);
        let b0 = (bf.floor() as usize).min(n - 1);
        let r1 = (r0 + 1).min(n - 1);
        let g1 = (g0 + 1).min(n - 1);
        let b1 = (b0 + 1).min(n - 1);

        let dr = rf - r0 as f32;
        let dg = gf - g0 as f32;
        let db = bf - b0 as f32;

        let at = |ri: usize, gi: usize, bi: usize| -> [f32; 3] {
            let idx = ((bi * n + gi) * n + ri) * 3;
            [self.table[idx], self.table[idx + 1], self.table[idx + 2]]
        };
        let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };

        let c00 = lerp3(at(r0, g0, b0), at(r1, g0, b0), dr);
        let c10 = lerp3(at(r0, g1, b0), at(r1, g1, b0), dr);
        let c01 = lerp3(at(r0, g0, b1), at(r1, g0, b1), dr);
        let c11 = lerp3(at(r0, g1, b1), at(r1, g1, b1), dr);

        let c0 = lerp3(c00, c10, dg);
        let c1 = lerp3(c01, c11, dg);
        let out = lerp3(c0, c1, db);
        [
            out[0].clamp(0.0, 1.0),
            out[1].clamp(0.0, 1.0),
            out[2].clamp(0.0, 1.0),
        ]
    }
}

pub fn parse_cube_lut(bytes: &[u8]) -> Result<CubeLut> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_LUT_BYTES {
        return Err(PikaError::Invalid("滤镜文件为空或超过 20 MiB"));
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| PikaError::Invalid("滤镜文件不是有效 UTF-8"))?;
    let mut title = String::new();
    let mut size: Option<usize> = None;
    let mut domain_min = [0.0f32; 3];
    let mut domain_max = [1.0f32; 3];
    let mut table: Vec<f32> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let upper = line.split_whitespace().next().unwrap_or("");
        if upper.eq_ignore_ascii_case("TITLE") {
            let rest = line[upper.len()..].trim();
            title = rest.trim_matches('"').trim().to_owned();
            continue;
        }
        if upper.eq_ignore_ascii_case("LUT_1D_SIZE") {
            return Err(PikaError::Unsupported(
                "仅支持 3D .cube 滤镜，不支持 1D LUT",
            ));
        }
        if upper.eq_ignore_ascii_case("LUT_3D_SIZE") {
            let val = line
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(PikaError::Invalid("LUT_3D_SIZE 格式无效"))?;
            if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&val) {
                return Err(PikaError::Invalid("LUT_3D_SIZE 需在 2..=65 之间"));
            }
            size = Some(val);
            table.reserve(val * val * val * 3);
            continue;
        }
        if upper.eq_ignore_ascii_case("DOMAIN_MIN") || upper.eq_ignore_ascii_case("DOMAIN_MAX") {
            let nums: Vec<f32> = line
                .split_whitespace()
                .skip(1)
                .take(3)
                .map(|s| s.parse::<f32>())
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| PikaError::Invalid("LUT DOMAIN 参数无效"))?;
            if nums.len() != 3 || nums.iter().any(|v| !v.is_finite()) {
                return Err(PikaError::Invalid("LUT DOMAIN 参数无效"));
            }
            if upper.eq_ignore_ascii_case("DOMAIN_MIN") {
                domain_min = [nums[0], nums[1], nums[2]];
            } else {
                domain_max = [nums[0], nums[1], nums[2]];
            }
            continue;
        }
        if upper.eq_ignore_ascii_case("LUT_3D_INPUT_RANGE") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(PikaError::Invalid("LUT 数据行格式无效"));
        };
        let (Ok(r), Ok(g), Ok(bl)) = (a.parse::<f32>(), b.parse::<f32>(), c.parse::<f32>()) else {
            return Err(PikaError::Invalid("LUT 数值无法解析"));
        };
        if !r.is_finite() || !g.is_finite() || !bl.is_finite() {
            return Err(PikaError::Invalid("LUT 包含非有限数值"));
        }
        table.push(r);
        table.push(g);
        table.push(bl);
    }

    let size = size.ok_or(PikaError::Invalid("缺少 LUT_3D_SIZE"))?;
    let expected = size * size * size * 3;
    if table.len() != expected {
        return Err(PikaError::Invalid("LUT 数据条目数量与尺寸不匹配"));
    }
    if (0..3).any(|i| domain_max[i] <= domain_min[i]) {
        return Err(PikaError::Invalid("LUT DOMAIN 范围无效"));
    }
    Ok(CubeLut {
        title,
        size,
        domain_min,
        domain_max,
        table,
    })
}

type CacheKey = (PathBuf, u64, u128);
static LUT_CACHE: OnceLock<Mutex<HashMap<CacheKey, Arc<CubeLut>>>> = OnceLock::new();

pub fn load_cube_lut(path: &Path) -> Result<Arc<CubeLut>> {
    let meta = fs::metadata(path).map_err(|_| PikaError::Invalid("找不到滤镜文件"))?;
    if meta.len() > MAX_LUT_BYTES {
        return Err(PikaError::Invalid("滤镜文件超过 20 MiB"));
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let key = (path.to_path_buf(), meta.len(), mtime);
    let cache = LUT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Ok(Arc::clone(hit));
        }
    }
    let bytes = fs::read(path)?;
    let lut = Arc::new(parse_cube_lut(&bytes)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 16 {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&lut));
    }
    Ok(lut)
}

#[inline]
fn srgb_to_linear(u: f32) -> f32 {
    if u <= 0.04045 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub fn apply_color_adjust(img: &mut RgbaImage, adj: &ColorAdjust) -> Result<()> {
    adj.validate()?;
    if adj.is_identity() {
        return Ok(());
    }
    let lut = match adj.lut_path.as_deref().map(str::trim) {
        Some(p) if !p.is_empty() && adj.lut_strength > 0.001 => Some(load_cube_lut(Path::new(p))?),
        _ => None,
    };
    let lut_strength = (adj.lut_strength as f32 / 100.0).clamp(0.0, 1.0);

    let has_basic = adj.exposure.abs() > 1e-4
        || adj.contrast.abs() > 1e-4
        || adj.highlights.abs() > 1e-4
        || adj.shadows.abs() > 1e-4
        || adj.temp.abs() > 1e-4
        || adj.tint.abs() > 1e-4
        || adj.vibrance.abs() > 1e-4
        || adj.saturation.abs() > 1e-4;

    let exp_mult = 2.0f32.powf(adj.exposure as f32);
    let contrast = (adj.contrast as f32 / 100.0) * 0.65;
    let contrast_factor = (1.0 + contrast) / (1.0 - contrast.min(0.95));
    let highlights = adj.highlights as f32 / 100.0;
    let shadows = adj.shadows as f32 / 100.0;
    let temp = adj.temp as f32 / 100.0;
    let tint = adj.tint as f32 / 100.0;
    let vibrance = adj.vibrance as f32 / 100.0;
    let saturation = adj.saturation as f32 / 100.0;

    // 预计算 256 级 sRGB -> linear 查表，显著加快全图处理速度。
    let to_lin: [f32; 256] = std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0));

    for px in img.pixels_mut() {
        let mut r = px[0] as f32 / 255.0;
        let mut g = px[1] as f32 / 255.0;
        let mut b = px[2] as f32 / 255.0;

        if has_basic {
            // 1. 线性光域曝光 + 白平衡
            let mut lr = to_lin[px[0] as usize];
            let mut lg = to_lin[px[1] as usize];
            let mut lb = to_lin[px[2] as usize];

            if adj.exposure.abs() > 1e-4 {
                lr *= exp_mult;
                lg *= exp_mult;
                lb *= exp_mult;
            }
            if adj.temp.abs() > 1e-4 || adj.tint.abs() > 1e-4 {
                lr *= 1.0 + temp * 0.22 + tint * 0.08;
                lg *= 1.0 - tint * 0.16;
                lb *= 1.0 - temp * 0.22 + tint * 0.08;
            }
            r = linear_to_srgb(lr);
            g = linear_to_srgb(lg);
            b = linear_to_srgb(lb);

            // 2. 高光与阴影（感知亮度权重）
            if adj.highlights.abs() > 1e-4 || adj.shadows.abs() > 1e-4 {
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let sh_mask = (1.0 - lum) * (1.0 - lum);
                let hi_mask = lum * lum;
                let delta = shadows * 0.35 * sh_mask + highlights * 0.35 * hi_mask;
                r = (r + delta).clamp(0.0, 1.0);
                g = (g + delta).clamp(0.0, 1.0);
                b = (b + delta).clamp(0.0, 1.0);
            }

            // 3. 对比度（以中灰 0.5 为支点）
            if adj.contrast.abs() > 1e-4 {
                r = ((r - 0.5) * contrast_factor + 0.5).clamp(0.0, 1.0);
                g = ((g - 0.5) * contrast_factor + 0.5).clamp(0.0, 1.0);
                b = ((b - 0.5) * contrast_factor + 0.5).clamp(0.0, 1.0);
            }

            // 4. 自然饱和度与饱和度
            if adj.vibrance.abs() > 1e-4 || adj.saturation.abs() > 1e-4 {
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                let sat = max_c - min_c;
                let vib_boost = vibrance * (1.0 - sat) * 0.8;
                let scale = (1.0 + saturation + vib_boost).max(0.0);
                r = (lum + (r - lum) * scale).clamp(0.0, 1.0);
                g = (lum + (g - lum) * scale).clamp(0.0, 1.0);
                b = (lum + (b - lum) * scale).clamp(0.0, 1.0);
            }
        }

        // 5. 3D LUT（.cube）三线性插值 + 强度混合
        if let Some(ref cube) = lut {
            let mapped = cube.sample(r, g, b);
            r += (mapped[0] - r) * lut_strength;
            g += (mapped[1] - g) * lut_strength;
            b += (mapped[2] - b) * lut_strength;
        }

        px[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const SAMPLE_INVERT_CUBE: &str = r#"
TITLE "Warm Invert Demo"
LUT_3D_SIZE 2
DOMAIN_MIN 0.0 0.0 0.0
DOMAIN_MAX 1.0 1.0 1.0
1.0 1.0 1.0
0.0 1.0 1.0
1.0 0.0 1.0
0.0 0.0 1.0
1.0 1.0 0.0
0.0 1.0 0.0
1.0 0.0 0.0
0.0 0.0 0.0
"#;

    #[test]
    fn parse_and_sample_cube_lut() {
        let lut = parse_cube_lut(SAMPLE_INVERT_CUBE.as_bytes()).unwrap();
        assert_eq!(lut.title, "Warm Invert Demo");
        assert_eq!(lut.size, 2);
        let mid = lut.sample(0.25, 0.5, 0.75);
        assert!((mid[0] - 0.75).abs() < 1e-4);
        assert!((mid[1] - 0.50).abs() < 1e-4);
        assert!((mid[2] - 0.25).abs() < 1e-4);
    }

    #[test]
    fn reject_invalid_or_1d_cube() {
        assert!(parse_cube_lut(b"LUT_1D_SIZE 2\n0 0 0\n1 1 1\n").is_err());
        assert!(parse_cube_lut(b"LUT_3D_SIZE 2\n0 0 0\n").is_err());
        assert!(parse_cube_lut(b"LUT_3D_SIZE 1\n0 0 0\n").is_err());
    }

    #[test]
    fn apply_basic_adjust_and_lut_strength() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([120, 120, 120, 255]));
        apply_color_adjust(&mut img, &ColorAdjust::default()).unwrap();
        assert_eq!(img.get_pixel(0, 0).0, [120, 120, 120, 255]);

        let bright = ColorAdjust {
            exposure: 1.0,
            temp: 40.0,
            ..Default::default()
        };
        apply_color_adjust(&mut img, &bright).unwrap();
        let p = img.get_pixel(0, 0).0;
        assert!(
            p[0] > 150 && p[0] > p[2],
            "expected brighter & warmer: {p:?}"
        );
    }
}
