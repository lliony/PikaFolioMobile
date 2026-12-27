import { Meta } from './types'

type Entry = [tag: number, type: number, count: number, bytes: number[]]
const uint = (n: number) => [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, n >>> 24]

// 用连分数还原 1/320 等快门速度和小数光圈。
function rational(value: number) {
  let a = 0,
    b = 1,
    c = 1,
    d = 0,
    x = value
  while (Number.isFinite(x)) {
    const k = Math.floor(x),
      n = k * c + a,
      q = k * d + b
    if (n > 0xffffffff || q > 0xffffffff) break
    a = c
    b = d
    c = n
    d = q
    if (c / d === value) break
    x = 1 / (x - k)
  }
  return [...uint(c), ...uint(d)]
}

function segment(m: Meta) {
  const root: Entry[] = [],
    sub: Entry[] = []
  function string(ifd: Entry[], tag: number, text?: string) {
    if (!text) return
    const bytes: number[] = []
    for (const ch of text) {
      if (ch === '\0') break
      const encoded = encodeURIComponent(ch).replace(/%([\da-f]{2})/gi, (_, h) =>
        String.fromCharCode(parseInt(h, 16)),
      )
      if (bytes.length + encoded.length > 511) break
      for (const byte of encoded) bytes.push(byte.charCodeAt(0))
    }
    bytes.push(0)
    ifd.push([tag, 2, bytes.length, bytes])
  }
  string(root, 271, m.make)
  string(root, 272, m.model)
  root.push([274, 3, 1, [1, 0]])
  string(root, 305, 'PikaFolio MiniProgram')
  string(root, 306, m.date)
  const offset = 8 + 6 + (root.length + 1) * 12
  root.push([34665, 4, 1, uint(offset)])
  function fraction(tag: number, value?: number) {
    if (value && value > 0 && value <= 0xffffffff) sub.push([tag, 5, 1, rational(value)])
  }
  fraction(33434, m.exposure)
  fraction(33437, m.aperture)
  if (m.iso && Number.isInteger(m.iso) && m.iso > 0 && m.iso <= 65535)
    sub.push([34855, 3, 1, uint(m.iso).slice(0, 2)])
  string(sub, 36867, m.date)
  fraction(37386, m.focal)
  string(sub, 42036, m.lens)

  // TIFF 偏移从字节序标记起算，两个目录之后按双字节对齐存放数据。
  const tiff = new Uint8Array(offset + 6 + sub.length * 12 + 6 * 512 + 24)
  const view = new DataView(tiff.buffer)
  tiff.set([73, 73, 42, 0, 8, 0, 0, 0])
  let tail = offset + 6 + sub.length * 12
  function directory(pos: number, entries: Entry[]) {
    view.setUint16(pos, entries.length, true)
    pos += 2
    for (const [tag, type, count, bytes] of entries) {
      view.setUint16(pos, tag, true)
      view.setUint16(pos + 2, type, true)
      view.setUint32(pos + 4, count, true)
      if (bytes.length <= 4) tiff.set(bytes, pos + 8)
      else {
        view.setUint32(pos + 8, tail, true)
        tiff.set(bytes, tail)
        tail += bytes.length + (bytes.length % 2)
      }
      pos += 12
    }
  }
  directory(8, root)
  directory(offset, sub)
  const size = tail + 8
  return Uint8Array.of(
    255,
    225,
    size >> 8,
    size & 255,
    69,
    120,
    105,
    102,
    0,
    0,
    ...tiff.subarray(0, tail),
  )
}

export function writeExif(buffer: ArrayBuffer, meta: Meta): ArrayBuffer {
  try {
    const data = new Uint8Array(buffer)
    if (data[0] !== 255 || data[1] !== 216) return buffer
    const parts: Uint8Array[] = []
    let p = 2,
      start = 2,
      insert = 2,
      removed = 0
    while (true) {
      const marker = p
      if (data[p++] !== 255) return buffer
      while (data[p] === 255) p++
      const tag = data[p++]
      if (tag === 217) break
      if (!tag || tag === 216 || p + 2 > data.length) return buffer
      const length = data[p] * 256 + data[p + 1]
      if (length < 2 || p + length > data.length) return buffer
      if (tag === 218) break
      p += length
      if (tag === 224 && marker === insert) insert = start = p
      if (tag === 225) {
        parts.push(data.subarray(start, marker))
        removed += p - marker
        start = p
      }
    }
    const app = segment(meta)
    const result = new Uint8Array(data.length - removed + app.length)
    let cursor = 0
    for (const part of [data.subarray(0, insert), app, ...parts, data.subarray(start)]) {
      result.set(part, cursor)
      cursor += part.length
    }
    return result.buffer
  } catch {
    return buffer
  }
}
