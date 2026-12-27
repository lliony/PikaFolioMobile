import { Meta } from './types'
export function exif(buffer: ArrayBuffer): Meta {
  const d = new DataView(buffer)
  try {
    if (d.getUint16(0) !== 0xffd8) return {}
    let p = 2
    while (p + 4 <= d.byteLength && d.getUint8(p) === 255) {
      const tag = d.getUint8(p + 1)
      if (tag === 218 || tag === 217) break
      const end = p + 2 + d.getUint16(p + 2)
      if (end <= p + 3 || end > d.byteLength) break
      if (
        tag !== 225 ||
        end - p < 18 ||
        d.getUint32(p + 4) !== 0x45786966 ||
        d.getUint16(p + 8) !== 0
      ) {
        p = end
        continue
      }
      const base = p + 10,
        le = d.getUint16(base) === 0x4949
      if (!le && d.getUint16(base) !== 0x4d4d) return {}
      const v = new DataView(buffer, base, end - base),
        u = (i: number) => v.getUint16(i, le),
        l = (i: number) => v.getUint32(i, le)
      if (u(2) !== 42) return {}
      const m: Meta = {}
      function read(offset: number, sub = false) {
        const n = u(offset)
        if (n > 1024 || offset + 2 + n * 12 > v.byteLength) throw Error()
        for (let j = 0; j < n; j++) {
          const i = offset + 2 + j * 12,
            k = u(i),
            type = u(i + 2),
            count = l(i + 4),
            a = i + 8
          if (type === 2 && count > 0 && count <= 512) {
            let s = '',
              o = count <= 4 ? a : l(a)
            for (let b = 0; b < count && v.getUint8(o + b); b++)
              s += String.fromCharCode(v.getUint8(o + b))
            if (/[^\x00-\x7f]/.test(s)) {
              try {
                s = decodeURIComponent(
                  s.replace(/./gs, (c) => '%' + c.charCodeAt(0).toString(16).padStart(2, '0')),
                )
              } catch {} // 兼容非 UTF-8 的相机字符串
            }
            s = s.trim()
            if (k === 305) m.software = s
            if (k === 271) m.make = s
            if (k === 272) m.model = s
            if (k === 42036) m.lens = s
            if (k === 36867 || (k === 306 && !m.date)) m.date = s
          } else if (type === 3 && count === 1) {
            if (k === 274 && u(a) >= 1 && u(a) <= 8) m.orientation = u(a)
            if (k === 34855) m.iso = u(a)
          } else if (type === 4 && k === 34665 && !sub) read(l(a), true)
          else if (type === 5 && count === 1) {
            const b = l(a),
              r = l(b) / l(b + 4)
            if (!Number.isFinite(r)) continue
            if (k === 33434) m.exposure = r
            if (k === 33437) m.aperture = r
            if (k === 37386) m.focal = r
          }
        }
      }
      read(l(4))
      return m
    }
  } catch {
    return {}
  }
  return {}
}
