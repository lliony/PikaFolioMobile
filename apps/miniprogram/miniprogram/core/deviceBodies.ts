import { Family, installable, ScreenRect } from './deviceRegistry'

export const MiB = 1024 * 1024
export const libraryLimit = 20 * MiB,
  packageLimit = 32 * MiB,
  pngLimit = 18 * MiB
export interface Body {
  name: string
  rect: ScreenRect
  bytes: number
  isCustom: boolean
  label: string
  family: Family
  warning: string
}
export type Stored = Body & { fileId: string }
export type Incoming = Body & { png: string }
export const used = (rows: Body[]) => rows.reduce((sum, b) => sum + b.bytes, 0)

export function checkRect(r: ScreenRect) {
  if (
    !r ||
    ![r.x, r.y, r.w, r.h, r.radius].every(Number.isFinite) ||
    r.x < 0 ||
    r.y < 0 ||
    r.w < 0.02 ||
    r.h < 0.02 ||
    r.x + r.w > 1.000001 ||
    r.y + r.h > 1.000001 ||
    r.radius < 0 ||
    r.radius > 0.5
  )
    throw Error('请检查标定，宽高至少 2%，不能超出机身，圆角最多 50%')
  const { x, y, w, h, radius } = r
  return { x, y, w, h, radius }
}

const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
const crcTable = Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = (n >>> 1) ^ (n & 1 ? 0xedb88320 : 0)
  return n
})
// 先限制解码大小并验证块边界和 CRC，落盘后再用原生图片解码器检查像素流。
export function inspectPNG(png: string) {
  if (typeof png !== 'string' || png.length % 4 || png.length < 60) throw Error('PNG 编码无效')
  const padding = png.endsWith('==') ? 2 : png.endsWith('=') ? 1 : 0
  const bytes = (png.length / 4) * 3 - padding
  if (bytes > pngLimit) throw Error('单张 PNG 不能超过 18 MiB')
  const data = new Uint8Array(bytes)
  let bits = 0,
    value = 0,
    pos = 0
  for (let i = 0; i < png.length - padding; i++) {
    const v = alphabet.indexOf(png[i])
    if (v < 0) throw Error('Base64 字符无效')
    value = (value << 6) | v
    bits += 6
    if (bits >= 8) data[pos++] = value >>> (bits -= 8)
  }
  if (value & ((1 << bits) - 1)) throw Error('Base64 尾部无效')
  const u = new DataView(data.buffer)
  if (
    u.getUint32(0) !== 0x89504e47 ||
    u.getUint32(4) !== 0x0d0a1a0a ||
    u.getUint32(8) !== 13 ||
    u.getUint32(12) !== 0x49484452
  )
    throw Error('请选择完整 PNG')
  const width = u.getUint32(16),
    height = u.getUint32(20)
  if (Math.min(width, height) < 2 || Math.max(width, height) > 2048) throw Error('PNG 宽高应在 2–2048 px')
  let alpha = data[25] === 4 || data[25] === 6,
    pixels = false
  for (let i = 8; i + 12 <= bytes;) {
    const length = u.getUint32(i),
      end = i + 8 + length,
      type = u.getUint32(i + 4)
    if (end + 4 > bytes) break
    let crc = -1
    for (let j = i + 4; j < end; j++) crc = crcTable[(crc ^ data[j]) & 255] ^ (crc >>> 8)
    if (~crc >>> 0 !== u.getUint32(end)) throw Error('PNG 校验失败')
    if (type === 0x74524e53) alpha = true
    if (type === 0x49444154 && length) pixels = true
    i = end + 4
    if (type === 0x49454e44) {
      if (i !== bytes || length || !pixels) break
      return { bytes, width, height, warning: alpha ? '' : '无透明通道' }
    }
  }
  throw Error('PNG 数据不完整')
}
function metadata(name: string, label?: string, family: Family = 'camera') {
  const v = installable.find((v) => v.name === name)
  if (v) return { name, label: v.label, family: v.family, isCustom: false }
  if (
    !/^private-[a-z0-9]+$/.test(name) ||
    typeof label !== 'string' ||
    !label.trim() ||
    label.length > 40 ||
    /[\x00-\x1f\\/]/.test(label) ||
    !['camera', 'phone'].includes(family)
  )
    throw Error('机身未登记或私有名称无效')
  return { name, label: label.trim(), family, isCustom: true }
}
export function singleBody(
  name: string,
  rect: ScreenRect,
  png: string,
  label?: string,
  family?: Family,
): Incoming {
  const { bytes, warning } = inspectPNG(png)
  return { ...metadata(name, label, family), rect: checkRect(rect), png, bytes, warning }
}
export function validateIndex(rows: Stored[]) {
  if (!Array.isArray(rows)) throw Error('机身索引损坏')
  const ids = new Set<string>(),
    names = new Set<string>()
  for (const b of rows) {
    if (
      !b ||
      typeof b.name !== 'string' ||
      typeof b.fileId !== 'string' ||
      !/^[a-z0-9]+\.png$/.test(b.fileId) ||
      ids.has(b.fileId) ||
      names.has(b.name) ||
      !Number.isInteger(b.bytes) ||
      b.bytes <= 0 ||
      b.bytes > pngLimit ||
      typeof b.warning !== 'string'
    )
      throw Error('机身索引损坏')
    const m = metadata(b.name, b.label, b.family)
    if (m.isCustom !== b.isCustom || m.family !== b.family || m.label !== b.label) throw Error('机身信息无效')
    checkRect(b.rect)
    ids.add(b.fileId)
    names.add(b.name)
  }
  if (used(rows) > libraryLimit) throw Error('机身库超过 20 MiB')
  return rows
}
export function planUpdate(old: Stored[], items: Incoming[], remove = '') {
  const names = new Set(items.map((b) => b.name))
  if (names.size !== items.length) throw Error('包内机身重复')
  if (remove) {
    if (items.length || !old.some((b) => b.name === remove)) throw Error('无效删除')
    if (old.some((b) => b.name !== remove && installable.find((v) => v.name === b.name)?.base === remove))
      throw Error('请先删除该机型的翻转与配色视图')
  }
  const keep = old.filter((b) => !names.has(b.name) && b.name !== remove)
  const total = used(keep) + used(items)
  if (total > libraryLimit) throw Error('素材库超过 20 MiB，请先移除闲置机身')
  return { keep, total, replaced: old.length - keep.length }
}
export function inspectPikabodies(raw: string, old: Stored[] = []) {
  if (raw.length > packageLimit) throw Error('素材包超过 32 MiB')
  let size = raw.length
  for (let i = 0; i < raw.length; i++) {
    const code = raw.codePointAt(i)!
    if (code > 65535) {
      size += 2
      i++
    } else if (code >= 128) size += code >= 2048 ? 2 : 1
  }
  if (size > packageLimit) throw Error('素材包超过 32 MiB')
  let data
  try {
    data = JSON.parse(raw)
  } catch {
    throw Error('素材包 JSON 无效')
  }
  if (!Array.isArray(data) || data.length > installable.length)
    throw Error('素材包视图数无效')
  const items = data.map((row) => {
    if (!row || Object.keys(row).length !== 3 || !installable.some((v) => v.name === row.name))
      throw Error('仅接受已登记的桌面机身')
    return singleBody(row.name, row.rect, row.png)
  })
  return { items, ...planUpdate(old, items) }
}
export function exportPikabodies(rows: Stored[], read: (id: string) => string) {
  const registered = validateIndex(rows).filter((b) => !b.isCustom)
  const raw = JSON.stringify(
    registered.map((b) => {
      const png = read(b.fileId)
      if (inspectPNG(png).bytes !== b.bytes) throw Error('素材大小异常')
      return { name: b.name, rect: checkRect(b.rect), png }
    }),
  )
  return { raw, skipped: rows.length - registered.length, count: registered.length }
}
