import { Photo, Style, Rect, Layout, params } from './types'
import { aspect, geometry, devicePlacement } from './geometry'
import { layout, Layer } from './collage'
import { day } from './naming'
import { Family, ScreenRect } from './deviceRegistry'
export interface DeviceLayer {
  image: Bitmap
  family: Family
  rect: ScreenRect
}
export interface Bitmap {
  width: number
  height: number
}
export interface Pen {
  fillStyle: string
  strokeStyle: string
  lineWidth: number
  font: string
  textAlign: string
  textBaseline: string
  globalAlpha: number
  shadowColor: string
  shadowBlur: number
  shadowOffsetY: number
  save(): void
  restore(): void
  beginPath(): void
  closePath(): void
  clip(): void
  fill(): void
  stroke(): void
  translate(x: number, y: number): void
  scale(x: number, y: number): void
  rotate(angle: number): void
  moveTo(x: number, y: number): void
  lineTo(x: number, y: number): void
  rect(x: number, y: number, w: number, h: number): void
  arc(x: number, y: number, r: number, a: number, b: number): void
  drawImage(image: Bitmap, x: number, y: number, w: number, h: number): void
  fillRect(x: number, y: number, w: number, h: number): void
  strokeRect(x: number, y: number, w: number, h: number): void
  fillText(s: string, x: number, y: number, w: number): void
}
export interface Scene {
  photos: Photo[]
  style: Style
  kind?: Layout
  horizontal?: boolean
  layers?: Partial<Layer>[]
}
export function plan(s: Scene) {
  const grid = s.kind ? layout(s.kind, s.photos.map(aspect), s.horizontal, s.layers) : undefined
  const g = geometry(grid ? grid.width / grid.height : aspect(s.photos[0]), s.style)
  return { ...g, grid }
}
export function ink(hex: string) {
  const n = parseInt(hex.slice(1), 16)
  return (n >> 16) * 299 + ((n >> 8) & 255) * 587 + (n & 255) * 114 > 144000 ? '#191715' : '#ffffff'
}
export function paintPhoto(c: Pen, p: Photo, img: Bitmap, b: Rect, zoom = 1) {
  c.save()
  c.beginPath()
  c.rect(b.x, b.y, b.w, b.h)
  c.clip()
  const r = aspect(p),
    w = Math.max(b.w, b.h * r) * zoom,
    h = w / r
  c.translate(b.x + b.w / 2, b.y + b.h / 2)
  const a = w / p.crop.w,
    d = h / p.crop.h
  c.translate((0.5 - p.crop.x) * a - w / 2, (0.5 - p.crop.y) * d - h / 2)
  c.rotate((p.turn * Math.PI) / 2)
  const [iw, ih] = p.turn % 2 ? [d, a] : [a, d]
  c.drawImage(img, -iw / 2, -ih / 2, iw, ih)
  c.restore()
}
function box(c: Pen, b: Rect, r: number) {
  const { x, y, w, h } = b
  r = Math.min(r, w / 2, h / 2)
  c.beginPath()
  ;[
    [x + w - r, y + r],
    [x + w - r, y + h - r],
    [x + r, y + h - r],
    [x + r, y + r],
  ].forEach(([a, b], i) => c.arc(a, b, r, ((i - 1) * Math.PI) / 2, (i * Math.PI) / 2))
  c.closePath()
}
function shadow(c: Pen, b: Rect, scale: number) {
  c.save()
  c.shadowColor = 'rgba(0,0,0,.55)'
  c.shadowBlur = 24 * scale
  c.shadowOffsetY = 12 * scale
  c.fillStyle = '#222'
  c.fillRect(b.x, b.y, b.w, b.h)
  c.restore()
}
export function render(
  c: Pen,
  s: Scene,
  images: Bitmap[],
  scale: number,
  logo?: Bitmap,
  png?: Bitmap,
  device?: DeviceLayer,
) {
  const { style: t, photos } = s,
    p = photos[0],
    m = p.meta,
    f = t.frame
  const { photo: b, height: H, grid, pad, footer } = plan(s)
  const paper = ['film', 'film-scan', 'camera-flip'].includes(f) ? '#191919' : t.paper
  const color = ink(paper),
    date = m.date?.slice(0, 10).replace(/:/g, '-') || day(p.time)
  const FONTS: Record<string, string> = {
    'sans-serif': '-apple-system, "SF Pro Text", "PingFang SC", "Noto Sans CJK SC", sans-serif',
    serif: '"New York", "Songti SC", "Noto Serif CJK SC", Georgia, serif',
    monospace: '"SF Mono", Menlo, Consolas, "PingFang SC", monospace',
  }
  function text(
    value: string,
    x: number,
    y: number,
    size: number,
    max: number,
    align = 'left',
    font = 'sans-serif',
  ) {
    const family = FONTS[font] || font
    c.font = size + 'px ' + family
    c.textBaseline = 'middle'
    c.textAlign = align
    c.fillText(value, x, y, max)
  }
  c.save()
  c.scale(scale, scale)
  c.fillStyle = paper
  c.fillRect(0, 0, 1000, H)
  if (f === 'floating' || f === 'journey' || (grid && s.kind === 'backdrop-strip')) {
    const area = f === 'floating' || f === 'journey' ? { x: 0, y: 0, w: 1000, h: H - footer } : b
    paintPhoto(c, p, images[0], area)
    if (f === 'floating') {
      c.save()
      c.globalAlpha = 0.095
      for (let i = 0; i < 32; i++)
        paintPhoto(c, p, images[0], { ...area, x: Math.sin(i * 5) * 28, y: Math.cos(i * 3) * 28 }, 1.2)
      c.restore()
    }
    c.fillStyle = 'rgba(0,0,0,.38)'
    c.fillRect(area.x, area.y, area.w, area.h)
    shadow(c, b, scale)
  }
  if (f === 'popout') {
    c.strokeStyle = '#81766a'
    c.lineWidth = 10
    c.strokeRect(14, 14, 972, H - 28)
    shadow(c, b, scale)
    c.strokeStyle = '#c9bfae'
    c.lineWidth = 18
    c.strokeRect(b.x, b.y, b.w, b.h)
  }
  if (f === 'torn') {
    c.fillStyle = '#d7cfc3'
    c.beginPath()
    for (let x = 0; x <= 1000; x += 5) c.lineTo(x, Math.abs(Math.sin(x * 7)) * 18)
    c.lineTo(1000, 0)
    c.lineTo(0, 0)
    c.fill()
  }
  const body = f === 'camera-flip' && device ? devicePlacement(b, device.image, device.rect) : undefined
  const area = body?.screen || b
  function drawBody() {
    if (!body || !device) return
    const { x, y, w, h } = body.frame
    c.save()
    c.translate(x + w / 2, y + h / 2)
    if (body.rotate270) c.rotate(-Math.PI / 2)
    const [iw, ih] = body.rotate270 ? [h, w] : [w, h]
    c.drawImage(device.image, -iw / 2, -ih / 2, iw, ih)
    c.restore()
  }
  if (device?.family === 'camera') drawBody()
  c.save()
  if (body) {
    box(c, area, body.radius)
    c.clip()
  } else if (f === 'journey' || f === 'camera-flip') {
    box(c, b, f === 'journey' ? 140 : 24)
    c.clip()
  }
  if (f === 'torn') {
    c.beginPath()
    for (let i = 0; i <= 200; i++) c.lineTo(b.x + (i * b.w) / 200, b.y + Math.sin(i * i) * 12)
    for (let i = 200; i >= 0; i--) c.lineTo(b.x + (i * b.w) / 200, b.y + b.h + Math.cos(i * i) * 14)
    c.closePath()
    c.clip()
  }
  if (grid) {
    c.beginPath()
    c.rect(area.x, area.y, area.w, area.h)
    c.clip()
    if (body) {
      const k = Math.max(area.w / grid.width, area.h / grid.height)
      c.translate(area.x + (area.w - grid.width * k) / 2, area.y + (area.h - grid.height * k) / 2)
      c.scale(k, k)
    } else {
      c.translate(b.x, b.y)
      c.scale(b.w / grid.width, b.h / grid.height)
    }
    grid.cells
      .map((cell, i) => ({ cell, i }))
      .sort((a, b) => a.cell.z - b.cell.z)
      .forEach(({ cell: q, i }) => {
        c.save()
        c.translate(q.x + q.w / 2, q.y + q.h / 2)
        c.rotate((q.angle * Math.PI) / 180)
        const rect = { x: -q.w / 2, y: -q.h / 2, w: q.w, h: q.h }
        if (s.kind === 'freeform' || s.kind === 'backdrop-strip') shadow(c, rect, scale)
        paintPhoto(c, photos[i], images[i], rect)
        c.restore()
      })
  } else paintPhoto(c, p, images[0], area, f === 'journey' ? t.zoom : 1)
  c.restore()
  if (device?.family === 'phone') drawBody()
  c.fillStyle = color
  c.strokeStyle = color
  c.lineWidth = 2
  if (f === 'film' || f === 'film-scan') {
    for (let x = 25; x < 980; x += 50)
      for (const y of [pad / 2, b.y + b.h + pad / 2]) {
        if (f === 'film') c.fillRect(x - 13, y - 10, 26, 20)
        else c.fillRect(x, y - 6, 2, 12)
      }
    if (f === 'film-scan') {
      c.fillStyle = '#f7ad4e'
      c.fillRect(55, 5, 225, 39)
      c.fillStyle = paper
      text('P I K A   /   ' + t.scan, 70, 25, 21, 180)
    }
  }
  if (body && t.device && t.device !== 'Pika X') text(t.device, 45, 45, 28, 470)
  if (f === 'camera-flip' && !body) {
    text(t.device, 45, 45, 28, 470)
    for (const x of [850, 910, 965]) {
      c.beginPath()
      c.arc(x, 45, 15, 0, 7)
      c.stroke()
    }
    c.strokeRect(20, b.y + 5, 45, 100)
  }
  const y = b.y + b.h + pad * 0.55
  if (f === 'poster') text(t.title || 'The Quiet Light', 500, y + 55, 72, 865, 'center', 'serif')
  if (f === 'polaroid') text(t.title || date, 500, y + 54, 49, 870, 'center', 'serif')
  if (f === 'fuji-recipe') {
    c.fillStyle = '#be4936'
    c.fillRect(45, y + 12, 8, 38)
    c.fillStyle = color
    text('FUJIFILM   /   ' + t.recipe, 70, y + 33, 31, 860)
  }
  if (f === 'travel') {
    c.fillRect(50, y + 7, 900, 2)
    text('TRAVEL   •   ' + date, 50, y + 27, 20, 800)
  }
  if (f === 'brand' || t.caption >= 0) {
    const cy = H - 57 - (f === 'popout' ? 15 : 0) - ((t.mark >= 0 || png) && t.position >= 12 ? 76 : 0),
      brand = t.brand || m.make || 'PikaFolio'
    let left = 48
    if (logo && t.caption !== 3 && (f === 'brand' || t.brand)) {
      const w = Math.min(166, (logo.width / logo.height) * 64),
        h = (w * logo.height) / logo.width
      if (color === '#ffffff') {
        c.fillStyle = '#fff'
        c.fillRect(38, cy - h / 2 - 6, w + 20, h + 12)
      }
      c.drawImage(logo, 48, cy - h / 2, w, h)
      left += w + 25
      c.fillStyle = color
    }
    if (f === 'brand' && left > 48 && t.caption >= 0) {
      c.fillRect(left - 13, cy - 24, 1.5, 48)
    }
    if (t.caption >= 0) {
      const a = t.title || m.model || brand,
        d = t.detail || params(m) || date
      if (t.caption === 2) {
        text(a, 500, cy - 20, 32, 560, 'center')
        text(d, 500, cy + 20, 23, 560, 'center')
      } else if (t.caption === 3) text(a + '   /   ' + d, 500, cy, 23, 910, 'center')
      else if (t.caption === 1) {
        text(a, left, cy, 32, 455 - left)
        c.fillRect(490, cy - 24, 2, 48)
        text(d, 950, cy, 23, 430, 'right')
      } else {
        text(a, left, cy - 18, 31, 550 - left)
        text(m.lens || date, left, cy + 20, 20, 550 - left)
        text(d, 950, cy, 24, 380, 'right')
      }
    } else if (!logo) text(brand, left, cy, 35, 800)
  }
  if (t.mark >= 0 || png) {
    const i = t.position,
      col = i % 3,
      row = Math.floor(i / 3),
      outer = i >= 9
    const h = Math.min(65, row === 4 ? 60 : outer && pad ? pad * 0.84 : b.h * 0.22),
      w = Math.min(300, png ? (h * png.width) / png.height : h * 4.4)
    const x = outer ? [32, 500 - w / 2, 968 - w][col] : b.x + [20, (b.w - w) / 2, b.w - w - 20][col]
    const y = outer
      ? row === 3
        ? Math.max(4, (pad - h) / 2)
        : H - h / 2 - 38
      : b.y + [12, (b.h - h) / 2, b.h - h - 12][row]
    c.globalAlpha = t.opacity / 100
    if (png) c.drawImage(png, x, y, w, h)
    else {
      c.fillStyle = outer ? color : '#ffffff'
      c.strokeStyle = '#bf3321'
      if (t.mark === 2) {
        box(c, { x, y, w, h }, h / 2)
        c.fillStyle = '#171717'
        c.fill()
        c.fillStyle = '#ffffff'
      }
      if (t.mark === 3) {
        c.lineWidth = 4
        c.strokeRect(x, y, w, h)
        c.fillStyle = '#bf3321'
      }
      if (t.mark === 1) c.fillStyle = '#ffad53'
      if (t.mark === 4) {
        c.fillRect(x, y, w, h)
        c.fillStyle = outer ? paper : '#242424'
        text(date.slice(0, 7), x + w * 0.3, y + h / 2, h * 0.36, w * 0.5, 'center')
        text(date.slice(8), x + w * 0.78, y + h / 2, h * 0.76, w * 0.32, 'center')
      } else
        text(
          t.mark === 1 ? date.replace(/-/g, '.') : t.water,
          x + w / 2,
          y + h / 2,
          h * 0.46,
          w * 0.9,
          'center',
          t.mark === 1 ? 'monospace' : 'sans-serif',
        )
    }
  }
  c.restore()
}
