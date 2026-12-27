import { Scene, Pen, plan, render } from '../core/canvasRenderer'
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
export async function draw(c: Canvas, s: Scene, limit: number, current = () => true) {
  const logo = brandData(s.style.brand || s.photos[0].meta.make || '')
  const images = await Promise.all(s.photos.map((p) => load(c, p.path)))
  const brand = logo ? await load(c, logo.image) : undefined,
    mark = s.style.png ? await load(c, s.style.png) : undefined
  if (!current()) return
  const h = plan(s).height,
    scale = limit / Math.max(1000, h)
  c.width = Math.max(1, Math.round(1000 * scale))
  c.height = Math.max(1, Math.round(h * scale))
  const repaint = (layers: Scene['layers']) =>
    render(c.getContext('2d') as unknown as Pen, { ...s, layers }, images, scale, brand, mark)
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
