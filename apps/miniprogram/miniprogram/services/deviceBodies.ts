import {
  Incoming,
  Stored,
  exportPikabodies,
  inspectPikabodies,
  inspectPNG,
  packageLimit,
  planUpdate,
  pngLimit,
  validateIndex,
} from '../core/deviceBodies'
import { resolveDevice } from '../core/deviceRegistry'
const toast = (title: string) => wx.showToast({ title, icon: 'none' })

const key = 'pika.device-bodies.v1'
const root = () => wx.env.USER_DATA_PATH
const dir = () => root() + '/device-bodies'
const fs = () => wx.getFileSystemManager()
export const makeId = () => Date.now().toString(36) + Math.random().toString(36).slice(2)
export function inventory(): Stored[] {
  const index = wx.getStorageSync(key)
  if (index === '' || index === undefined) return []
  if (index?.version !== 1) throw Error('无法读取机身库版本')
  return validateIndex(index.rows)
}
export function availableBodies() {
  const rows = inventory()
  if (!rows.length || !fs().readdirSync(root()).includes('device-bodies')) return []
  const files = new Set(fs().readdirSync(dir()))
  return rows.filter((b) => files.has(b.fileId))
}
export function deviceSource(model?: string, selection?: string) {
  const rows = availableBodies()
  const result = resolveDevice(model, selection, rows)
  const local = rows.find((b) => b.name === result.body.name)
  return { ...result, path: local ? dir() + '/' + local.fileId : '/devices/' + result.body.name }
}
function clean(rows: Stored[]) {
  try {
    const saved = new Set(rows.map((b) => b.fileId))
    if (!fs().readdirSync(root()).includes('device-bodies')) return
    for (const id of fs().readdirSync(dir()))
      if (/^[a-z0-9]+\.png$/.test(id) && !saved.has(id)) fs().unlinkSync(dir() + '/' + id)
  } catch {
    toast('部分临时机身将在下次启动清理')
  }
}
export function recover() {
  try {
    clean(inventory())
  } catch {
    toast('设备索引异常，已保留原文件')
  }
}
function decode(path: string) {
  return new Promise<void>((resolve, reject) => {
    const image = wx.createOffscreenCanvas({ type: '2d', width: 2, height: 2 }).createImage()
    image.onload = () => resolve()
    image.onerror = () => reject(Error('PNG 无法解码，请重新选择'))
    image.src = path
  })
}
// 文件名不可变，Storage 的单次写入是唯一提交点。串行执行，清理不会碰到并发暂存文件。
let pending = Promise.resolve()
export function update(items: Incoming[], remove = '') {
  const run = pending.then(async () => {
    const old = inventory()
    const { keep } = planUpdate(old, items, remove)
    clean(old)
    if (!fs().readdirSync(root()).includes('device-bodies')) fs().mkdirSync(dir())
    const files = new Set(fs().readdirSync(dir()))
    const added = items.map(({ png, ...meta }) => {
      const fileId = makeId() + '.png'
      if (files.has(fileId)) throw Error('文件名冲突，请重试')
      files.add(fileId)
      return { ...meta, fileId }
    })
    const next = validateIndex([...keep, ...added])
    try {
      for (const [i, row] of added.entries()) {
        const path = dir() + '/' + row.fileId
        fs().writeFileSync(path, items[i].png, 'base64')
        if ((fs().statSync(path) as WechatMiniprogram.Stats).size !== row.bytes) throw Error('写入不完整')
        await decode(path)
      }
      wx.setStorageSync(key, { version: 1, rows: next })
    } finally {
      // 写入报错也按实际持久化的索引回收，读取异常时保留两版。
      recover()
    }
  })
  pending = run.catch(() => undefined)
  return run
}
export async function choosePackage() {
  const {
    tempFiles: [file],
  } = await wx.chooseMessageFile({ count: 1, type: 'file', extension: ['pikabodies'] })
  if (!/\.pikabodies$/i.test(file.name)) throw Error('请选择 .pikabodies 文件')
  if (file.size > packageLimit || (fs().statSync(file.path) as WechatMiniprogram.Stats).size > packageLimit)
    throw Error('素材包超过 32 MiB')
  return inspectPikabodies(fs().readFileSync(file.path, 'utf8') as string, inventory())
}
export async function chooseBody() {
  const {
    tempFiles: [file],
  } = await wx.chooseMedia({ count: 1, mediaType: ['image'], sourceType: ['album'], sizeType: ['original'] })
  const path = file.tempFilePath
  if (file.size > pngLimit || (fs().statSync(path) as WechatMiniprogram.Stats).size > pngLimit)
    throw Error('单张 PNG 不能超过 18 MiB')
  const png = fs().readFileSync(path, 'base64') as string
  return { path, png, ...inspectPNG(png) }
}
export async function backup() {
  const { raw, count, skipped } = exportPikabodies(
    inventory(),
    (id) => fs().readFileSync(dir() + '/' + id, 'base64') as string,
  )
  const summary = '可备份 ' + count + ' 个视图，跳过 ' + skipped + ' 个私有机身'
  if (!count) throw Error(summary)
  if (!(await wx.showModal({ title: '桌面兼容备份', content: summary, confirmText: '导出' })).confirm) return
  const share = typeof wx.shareFileMessage === 'function' && wx.canIUse('shareFileMessage')
  const fileName = 'PikaFolio.pikabodies',
    filePath = root() + '/' + (share ? makeId() + '-' : '') + fileName
  fs().writeFileSync(filePath, raw, 'utf8')
  if (share) {
    try {
      await wx.shareFileMessage({ filePath, fileName })
      return
    } finally {
      fs().unlinkSync(filePath)
    }
  }
  if (
    (
      await wx.showModal({
        title: '当前版本不支持转发文件',
        content: '已保存到本地 ' + fileName + '，下次备份将覆盖。可复制路径。',
        confirmText: '复制路径',
      })
    ).confirm
  )
    await wx.setClipboardData({ data: filePath })
}
