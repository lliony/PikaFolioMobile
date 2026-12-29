export interface CubeLut {
  title: string
  size: number
  domainMin: [number, number, number]
  domainMax: [number, number, number]
  table: Float32Array
}

export interface ColorAdjust {
  lutId?: string
  lutStrength: number
  exposure: number
  contrast: number
  highlights: number
  shadows: number
  temp: number
  tint: number
  vibrance: number
  saturation: number
}

export const defaultColor: ColorAdjust = {
  lutId: '',
  lutStrength: 100,
  exposure: 0,
  contrast: 0,
  highlights: 0,
  shadows: 0,
  temp: 0,
  tint: 0,
  vibrance: 0,
  saturation: 0,
}

export const MAX_LUT_BYTES = 20 * 1024 * 1024

export function isColorIdentity(c?: Partial<ColorAdjust>): boolean {
  if (!c) return true
  const hasLut = !!c.lutId && (c.lutStrength ?? 100) > 0.001
  return (
    !hasLut &&
    Math.abs(c.exposure || 0) < 1e-4 &&
    Math.abs(c.contrast || 0) < 1e-4 &&
    Math.abs(c.highlights || 0) < 1e-4 &&
    Math.abs(c.shadows || 0) < 1e-4 &&
    Math.abs(c.temp || 0) < 1e-4 &&
    Math.abs(c.tint || 0) < 1e-4 &&
    Math.abs(c.vibrance || 0) < 1e-4 &&
    Math.abs(c.saturation || 0) < 1e-4
  )
}

export function parseCubeLut(text: string): CubeLut {
  if (!text || text.length > MAX_LUT_BYTES) throw Error('滤镜文件为空或超过 20 MiB')
  let title = ''
  let size = 0
  let domainMin: [number, number, number] = [0, 0, 0]
  let domainMax: [number, number, number] = [1, 1, 1]
  const raw: number[] = []
  const lines = text.split(/\r?\n/)
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].replace(/^\uFEFF/, '').trim()
    if (!line || line[0] === '#') continue
    const parts = line.split(/\s+/)
    const head = parts[0].toUpperCase()
    if (head === 'TITLE') {
      title = line
        .slice(parts[0].length)
        .trim()
        .replace(/^"|"$/g, '')
        .trim()
      continue
    }
    if (head === 'LUT_1D_SIZE') throw Error('仅支持 3D .cube 滤镜，不支持 1D LUT')
    if (head === 'LUT_3D_SIZE') {
      const n = Number(parts[1])
      if (!Number.isInteger(n) || n < 2 || n > 65) throw Error('LUT_3D_SIZE 需在 2..=65 之间')
      size = n
      continue
    }
    if (head === 'DOMAIN_MIN' || head === 'DOMAIN_MAX') {
      const nums = parts.slice(1, 4).map(Number)
      if (nums.length !== 3 || nums.some((v) => !Number.isFinite(v)))
        throw Error('LUT DOMAIN 参数无效')
      if (head === 'DOMAIN_MIN') domainMin = [nums[0], nums[1], nums[2]]
      else domainMax = [nums[0], nums[1], nums[2]]
      continue
    }
    if (head === 'LUT_3D_INPUT_RANGE') continue
    if (parts.length < 3) throw Error('LUT 数据行格式无效')
    const r = Number(parts[0]),
      g = Number(parts[1]),
      b = Number(parts[2])
    if (!Number.isFinite(r) || !Number.isFinite(g) || !Number.isFinite(b))
      throw Error('LUT 数值无法解析')
    raw.push(r, g, b)
  }
  if (!size) throw Error('缺少 LUT_3D_SIZE')
  if (raw.length !== size * size * size * 3) throw Error('LUT 数据条目数量与尺寸不匹配')
  for (let i = 0; i < 3; i++) {
    if (domainMax[i] <= domainMin[i]) throw Error('LUT DOMAIN 范围无效')
  }
  return { title, size, domainMin, domainMax, table: new Float32Array(raw) }
}

const TO_LIN = new Float32Array(256)
for (let i = 0; i < 256; i++) {
  const u = i / 255
  TO_LIN[i] = u <= 0.04045 ? u / 12.92 : Math.pow((u + 0.055) / 1.055, 2.4)
}

function linearToSrgb(v: number): number {
  if (v <= 0) return 0
  if (v >= 1) return 1
  return v <= 0.0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - 0.055
}

export function sampleCubeLut(lut: CubeLut, r: number, g: number, b: number): [number, number, number] {
  const n = lut.size
  const maxI = n - 1
  const span0 = Math.max(1e-6, lut.domainMax[0] - lut.domainMin[0])
  const span1 = Math.max(1e-6, lut.domainMax[1] - lut.domainMin[1])
  const span2 = Math.max(1e-6, lut.domainMax[2] - lut.domainMin[2])
  const rf = Math.max(0, Math.min(1, (r - lut.domainMin[0]) / span0)) * maxI
  const gf = Math.max(0, Math.min(1, (g - lut.domainMin[1]) / span1)) * maxI
  const bf = Math.max(0, Math.min(1, (b - lut.domainMin[2]) / span2)) * maxI
  const r0 = Math.min(maxI, Math.floor(rf))
  const g0 = Math.min(maxI, Math.floor(gf))
  const b0 = Math.min(maxI, Math.floor(bf))
  const r1 = Math.min(maxI, r0 + 1)
  const g1 = Math.min(maxI, g0 + 1)
  const b1 = Math.min(maxI, b0 + 1)
  const dr = rf - r0
  const dg = gf - g0
  const db = bf - b0
  const t = lut.table
  const idx = (ri: number, gi: number, bi: number) => ((bi * n + gi) * n + ri) * 3
  const i000 = idx(r0, g0, b0),
    i100 = idx(r1, g0, b0),
    i010 = idx(r0, g1, b0),
    i110 = idx(r1, g1, b0),
    i001 = idx(r0, g0, b1),
    i101 = idx(r1, g0, b1),
    i011 = idx(r0, g1, b1),
    i111 = idx(r1, g1, b1)
  const out: [number, number, number] = [0, 0, 0]
  for (let ch = 0; ch < 3; ch++) {
    const c00 = t[i000 + ch] + (t[i100 + ch] - t[i000 + ch]) * dr
    const c10 = t[i010 + ch] + (t[i110 + ch] - t[i010 + ch]) * dr
    const c01 = t[i001 + ch] + (t[i101 + ch] - t[i001 + ch]) * dr
    const c11 = t[i011 + ch] + (t[i111 + ch] - t[i011 + ch]) * dr
    const c0 = c00 + (c10 - c00) * dg
    const c1 = c01 + (c11 - c01) * dg
    out[ch] = Math.max(0, Math.min(1, c0 + (c1 - c0) * db))
  }
  return out
}

export function applyColorAdjust(data: Uint8ClampedArray, adj: ColorAdjust, lut?: CubeLut): void {
  if (isColorIdentity(adj)) return
  const hasBasic =
    Math.abs(adj.exposure) > 1e-4 ||
    Math.abs(adj.contrast) > 1e-4 ||
    Math.abs(adj.highlights) > 1e-4 ||
    Math.abs(adj.shadows) > 1e-4 ||
    Math.abs(adj.temp) > 1e-4 ||
    Math.abs(adj.tint) > 1e-4 ||
    Math.abs(adj.vibrance) > 1e-4 ||
    Math.abs(adj.saturation) > 1e-4
  const expMult = Math.pow(2, adj.exposure)
  const contrast = (adj.contrast / 100) * 0.65
  const contrastFactor = (1 + contrast) / (1 - Math.min(0.95, contrast))
  const highlights = adj.highlights / 100
  const shadows = adj.shadows / 100
  const temp = adj.temp / 100
  const tint = adj.tint / 100
  const vibrance = adj.vibrance / 100
  const saturation = adj.saturation / 100
  const lutStrength = Math.max(0, Math.min(1, adj.lutStrength / 100))

  for (let i = 0; i < data.length; i += 4) {
    let r = data[i] / 255
    let g = data[i + 1] / 255
    let b = data[i + 2] / 255

    if (hasBasic) {
      let lr = TO_LIN[data[i]]
      let lg = TO_LIN[data[i + 1]]
      let lb = TO_LIN[data[i + 2]]
      if (Math.abs(adj.exposure) > 1e-4) {
        lr *= expMult
        lg *= expMult
        lb *= expMult
      }
      if (Math.abs(adj.temp) > 1e-4 || Math.abs(adj.tint) > 1e-4) {
        lr *= 1 + temp * 0.22 + tint * 0.08
        lg *= 1 - tint * 0.16
        lb *= 1 - temp * 0.22 + tint * 0.08
      }
      r = linearToSrgb(lr)
      g = linearToSrgb(lg)
      b = linearToSrgb(lb)

      if (Math.abs(adj.highlights) > 1e-4 || Math.abs(adj.shadows) > 1e-4) {
        const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
        const shMask = (1 - lum) * (1 - lum)
        const hiMask = lum * lum
        const delta = shadows * 0.35 * shMask + highlights * 0.35 * hiMask
        r = Math.max(0, Math.min(1, r + delta))
        g = Math.max(0, Math.min(1, g + delta))
        b = Math.max(0, Math.min(1, b + delta))
      }
      if (Math.abs(adj.contrast) > 1e-4) {
        r = Math.max(0, Math.min(1, (r - 0.5) * contrastFactor + 0.5))
        g = Math.max(0, Math.min(1, (g - 0.5) * contrastFactor + 0.5))
        b = Math.max(0, Math.min(1, (b - 0.5) * contrastFactor + 0.5))
      }
      if (Math.abs(adj.vibrance) > 1e-4 || Math.abs(adj.saturation) > 1e-4) {
        const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
        const maxC = Math.max(r, g, b)
        const minC = Math.min(r, g, b)
        const sat = maxC - minC
        const vibBoost = vibrance * (1 - sat) * 0.8
        const scale = Math.max(0, 1 + saturation + vibBoost)
        r = Math.max(0, Math.min(1, lum + (r - lum) * scale))
        g = Math.max(0, Math.min(1, lum + (g - lum) * scale))
        b = Math.max(0, Math.min(1, lum + (b - lum) * scale))
      }
    }

    if (lut && lutStrength > 0.001) {
      const [mr, mg, mb] = sampleCubeLut(lut, r, g, b)
      r += (mr - r) * lutStrength
      g += (mg - g) * lutStrength
      b += (mb - b) * lutStrength
    }

    data[i] = Math.round(Math.max(0, Math.min(1, r)) * 255)
    data[i + 1] = Math.round(Math.max(0, Math.min(1, g)) * 255)
    data[i + 2] = Math.round(Math.max(0, Math.min(1, b)) * 255)
  }
}
