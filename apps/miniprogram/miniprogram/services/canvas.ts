import { deviceSource } from './deviceBodies'
import { loadLut } from './luts'
import { applyColorAdjust, isColorIdentity } from '../core/lut'
import { DeviceLayer, Bitmap, Scene, Pen, plan, render } from '../core/canvasRenderer'
import { brandData } from '../core/brands'
import { dhash } from '../core/burst'
export type Canvas = WechatMiniprogram.Canvas
export function node(id: string) {
  return new Promise<Canvas>((resolve, reject) =>
    wx
      .createSelectorQuery()
      .select('#' + id)
      .node((r) => (r?.node ? resolve(r.node as Canvas) : reject(Error('画布不可用'))))
      .exec(),
  )
}
export function load(c: Canvas | WechatMiniprogram.OffscreenCanvas, path: string) {
  return new Promise<WechatMiniprogram.Image>((resolve, reject) => {
    const i = c.createImage()
    i.onload = () => resolve(i)
    i.onerror = () => reject(Error('图片加载失败'))
    i.src = path
  })
}
export async function hash(path: string) {
  const c = wx.createOffscreenCanvas({ type: '2d', width: 9, height: 8 }),
    ctx = c.getContext('2d')
  ctx.drawImage(await load(c, path), 0, 0, 9, 8)
  const a = ctx.getImageData(0, 0, 9, 8).data,
    g = []
  for (let i = 0; i < a.length; i += 4) g.push(a[i] * 0.299 + a[i + 1] * 0.587 + a[i + 2] * 0.114)
  return dhash(g)
}
// 预览舞台和位图共用同一组尺寸，导出分辨率仍由输出设置决定。
export function previewSize(ratio: number) {
  const w = wx.getWindowInfo()
  const stageHeight = w.windowHeight * (w.windowHeight <= 700 ? 0.36 : 0.44)
  const width = Math.min(w.windowWidth * 0.98, (stageHeight - 12) / ratio)
  const height = width * ratio
  const limit = Math.min(1440, Math.ceil(Math.max(width, height) * w.pixelRatio))
  return { stageHeight, width, height, limit }
}
let cached: { path: string; layer: DeviceLayer } | undefined
async function bodyLayer(c: Canvas, s: Scene) {
  if (s.style.frame !== 'camera-flip') return
  const { path, body } = deviceSource(s.photos[0].meta.model, s.style.deviceView)
  if (cached?.path === path) return cached.layer
  const layer = { image: await load(c, path), rect: body.rect, family: body.family }
  cached = { path, layer }
  return layer
}
export async function draw(c: Canvas, s: Scene, limit: number, current = () => true) {
  const logo = brandData(s.style.brand || s.photos[0].meta.make || '')
  const images: Bitmap[] = []
  const color = s.style.color
  const grade = !s.kind && !!color && !isColorIdentity(color)
  const lut = grade && color.lutId ? loadLut(color.lutId) : undefined
  // 拼图仅保留缩小后的位图，避免并发解码整组原片。单图保留原始裁切精度。
  const budget = Math.min(24000000, 2 * limit * limit) / s.photos.length
  for (const photo of s.photos) {
    if (!current()) return
    const image = await load(c, photo.path)
    if (!current()) return
    const scale = Math.sqrt(budget / (image.width * image.height))
    if ((s.photos.length > 1 && scale < 1) || grade) {
      const cap = grade ? Math.min(1, limit / Math.max(image.width, image.height, 1)) : 1
      const factor = s.photos.length > 1 ? Math.min(scale, cap) : cap
      const width = Math.max(1, Math.floor(image.width * factor))
      const height = Math.max(1, Math.floor(image.height * factor))
      const tile = wx.createOffscreenCanvas({ type: '2d', width, height })
      const ctx = tile.getContext('2d')
      ctx.drawImage(image, 0, 0, width, height)
      if (grade && color) {
        const imgData = ctx.getImageData(0, 0, width, height)
        applyColorAdjust(imgData.data, color, lut)
        ctx.putImageData(imgData, 0, 0)
      }
      images.push(tile)
    } else images.push(image)
  }
  const brand = logo ? await load(c, logo.image) : undefined,
    mark = s.style.png ? await load(c, s.style.png) : undefined
  if (!current()) return
  const device = await bodyLayer(c, s)
  if (!current()) return
  const h = plan(s).height,
    scale = limit / Math.max(1000, h)
  c.width = Math.max(1, Math.round(1000 * scale))
  c.height = Math.max(1, Math.round(h * scale))
  const repaint = (layers: Scene['layers']) =>
    render(c.getContext('2d') as unknown as Pen, { ...s, layers }, images, scale, brand, mark, device)
  repaint(s.layers)
  return repaint
}
export async function output(s: Scene, limit: number, fileType: 'jpg' | 'png', quality = 0.92) {
  const canvas = await node('output')
  await draw(canvas, s, limit)
  return new Promise<string>((resolve, reject) =>
    wx.canvasToTempFilePath({
      canvas,
      fileType,
      quality,
      width: canvas.width,
      height: canvas.height,
      destWidth: canvas.width,
      destHeight: canvas.height,
      success: (r) => resolve(r.tempFilePath),
      fail: reject,
    }),
  )
}
