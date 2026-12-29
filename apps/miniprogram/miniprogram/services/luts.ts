import { CubeLut, MAX_LUT_BYTES, parseCubeLut } from '../core/lut'

export interface LutEntry {
  id: string
  name: string
  path: string
  size: number
}

const KEY = 'pikafolio.luts.v1'
const cache = new Map<string, CubeLut>()

export function listLuts(): LutEntry[] {
  const raw = wx.getStorageSync(KEY)
  if (!Array.isArray(raw)) return []
  return raw.filter((item): item is LutEntry => !!item?.id && !!item?.path)
}

function saveLuts(list: LutEntry[]) {
  wx.setStorageSync(KEY, list)
}

export function loadLut(id?: string): CubeLut | undefined {
  if (!id) return undefined
  const hit = cache.get(id)
  if (hit) return hit
  const entry = listLuts().find((e) => e.id === id)
  if (!entry) return undefined
  try {
    const text = wx.getFileSystemManager().readFileSync(entry.path, 'utf8') as string
    const parsed = parseCubeLut(text)
    if (cache.size >= 8) cache.clear()
    cache.set(id, parsed)
    return parsed
  } catch {
    return undefined
  }
}

export function importLutFromFile(tempPath: string, fileName?: string, fileSize?: number): LutEntry {
  if (typeof fileSize === 'number' && (fileSize <= 0 || fileSize > MAX_LUT_BYTES)) {
    throw Error('滤镜文件为空或超过 20 MiB')
  }
  const fs = wx.getFileSystemManager()
  const text = fs.readFileSync(tempPath, 'utf8') as string
  const parsed = parseCubeLut(text)
  const id = 'lut-' + Date.now() + '-' + Math.random().toString(36).slice(2, 6)
  const path = `${wx.env.USER_DATA_PATH}/${id}.cube`
  fs.writeFileSync(path, text, 'utf8')
  const baseName = (fileName || '未命名滤镜').replace(/\.cube$/i, '').trim()
  const entry: LutEntry = {
    id,
    name: parsed.title || baseName || '未命名滤镜',
    path,
    size: parsed.size,
  }
  const next = [entry, ...listLuts()]
  saveLuts(next)
  cache.set(id, parsed)
  return entry
}

export function deleteLut(id: string): LutEntry[] {
  const list = listLuts()
  const target = list.find((e) => e.id === id)
  if (target) {
    try {
      wx.getFileSystemManager().unlinkSync(target.path)
    } catch {}
  }
  cache.delete(id)
  const next = list.filter((e) => e.id !== id)
  saveLuts(next)
  return next
}
