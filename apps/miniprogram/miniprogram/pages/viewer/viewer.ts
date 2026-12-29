import { db, basePhoto, inset, theme, Tap, ds, toast } from '../../services/store'
import { aspect, crop, rotate } from '../../core/geometry'
import { brandData } from '../../core/brands'
import { crops, params, Photo } from '../../core/types'
import { shareImage } from '../../services/media'
import { load, node } from '../../services/canvas'
import { usageMark } from '../../services/usage'
let timer: number | undefined,
  last = 0,
  held = false,
  moved = false,
  pinched = false,
  viewed = false
let gesture:
  { x: number; y: number; span: number; zoom: number; panX: number; panY: number } | undefined
function points(e: Tap) {
  const [a, b] = e.touches
  return {
    x: b ? (a.clientX + b.clientX) / 2 : a.clientX,
    y: b ? (a.clientY + b.clientY) / 2 : a.clientY,
    span: b ? Math.max(1, Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY)) : 0,
  }
}
function cancelTap() {
  if (timer !== undefined) clearTimeout(timer)
  timer = undefined
  last = 0
}
function stageWidth(ratio: number, hidden: boolean) {
  const w = wx.getWindowInfo()
  return Math.min(w.windowWidth, ratio * w.windowHeight * (hidden ? 0.86 : 0.56))
}
function fit(p: Photo, hidden: boolean) {
  const r = aspect(p),
    width = stageWidth(r, hidden)
  const a = 100 / p.crop.w,
    b = 100 / p.crop.h
  return {
    box: 'width:' + width + 'px;height:' + width / r + 'px',
    image:
      'width:' +
      (p.turn % 2 ? b / r : a) +
      '%;height:' +
      (p.turn % 2 ? a * r : b) +
      '%;left:' +
      (0.5 - p.crop.x) * a +
      '%;top:' +
      (0.5 - p.crop.y) * b +
      '%;transform:translate(-50%,-50%) rotate(' +
      90 * p.turn +
      'deg)',
  }
}
Page({
  data: {
    ...inset(),
    theme: theme(),
    p: basePhoto(),
    photos: [] as Photo[],
    index: 0,
    info: '',
    logo: '',
    zoom: 1,
    panX: 0,
    panY: 0,
    compare: false,
    original: false,
    hide: false,
    showInfo: true,
    cut: false,
    crops,
    box: '',
    image: '',
    tools: ['flag', 'reject', 'rotate', 'crop', 'compare', 'info'],
    labels: ['留旗', '弃旗', '顺转', '裁切', '对比', '参数'],
  },
  onLoad(q) {
    viewed = false
    this.select(
      Math.max(
        0,
        db.state.photos.findIndex((p) => p.id === q.id),
      ),
    )
  },
  onShow() {
    this.setData({ theme: theme() })
  },
  onReady() {
    if (!viewed && this.data.p.path) {
      viewed = true
      usageMark('view')
    }
    this.histogram()
  },
  onUnload() {
    cancelTap()
    gesture = undefined
    viewed = false
  },
  select(index: number) {
    cancelTap()
    const photos = db.state.photos,
      p = photos[index]
    this.setData({
      photos,
      p,
      index,
      info: params(p.meta),
      logo: brandData(p.meta.make || '')?.image || '',
      zoom: 1,
      panX: 0,
      panY: 0,
      ...fit(p, this.data.hide),
    })
  },
  async histogram() {
    try {
      const p = this.data.p,
        c = await node('hist'),
        img = await load(c, p.path)
      if (this.data.p.id !== p.id) return
      c.width = 180
      c.height = 80
      const ctx = c.getContext('2d')
      ctx.drawImage(img, 0, 0, 180, 80)
      const data = ctx.getImageData(0, 0, 180, 80).data
      ctx.clearRect(0, 0, 180, 80)
      ;['#ff7769', '#66d993', '#66acf8'].forEach((color, k) => {
        const bins = Array(60).fill(0)
        for (let i = k; i < data.length; i += 4) bins[Math.floor((data[i] * 60) / 256)]++
        const peak = Math.max(...bins)
        ctx.globalAlpha = 0.6
        ctx.fillStyle = color
        ctx.beginPath()
        ctx.moveTo(0, 80)
        bins.forEach((v, i) => ctx.lineTo(i * 3, 80 - 78 * Math.sqrt(v / peak)))
        ctx.lineTo(180, 80)
        ctx.fill()
      })
    } catch {
      if (this.data.showInfo && !this.data.hide) toast('直方图不可用')
    }
  },
  pick(e: Tap) {
    this.select(+ds(e).i)
    this.histogram()
  },
  change(patch: Partial<Photo>) {
    db.update([this.data.p.id], patch)
    this.select(this.data.index)
  },
  queue() {
    this.change({ queue: !this.data.p.queue })
  },
  rate(e: Tap) {
    const n = +ds(e).n
    const next = this.data.p.stars === n ? 0 : n
    if (next === this.data.p.stars) return
    this.change({ stars: next })
    usageMark('rate')
  },
  tool(e: Tap) {
    const { p, cut, compare, showInfo } = this.data
    switch (ds(e).k) {
      case 'flag': {
        const next = p.flag === 1 ? 0 : 1
        this.change({ flag: next })
        usageMark('rate')
        return
      }
      case 'reject': {
        const next = p.flag === -1 ? 0 : -1
        this.change({ flag: next })
        usageMark('rate')
        return
      }
      case 'rotate':
        return this.change(rotate(p))
      case 'crop':
        return this.setData({ cut: !cut, compare: false })
      case 'compare':
        return this.setData({ compare: !compare, cut: false })
      case 'info':
        this.setData({ showInfo: !showInfo }, () => {
          if (!showInfo) this.histogram()
        })
    }
  },
  ratio(e: Tap) {
    const prev = this.data.p.crop
    const next = crop(this.data.p, +ds(e).i)
    this.change(next)
    if (
      prev.x !== next.crop.x ||
      prev.y !== next.crop.y ||
      prev.w !== next.crop.w ||
      prev.h !== next.crop.h
    ) {
      usageMark('crop')
    }
  },
  tap() {
    if (held || moved) {
      held = false
      return
    }
    if (timer !== undefined) clearTimeout(timer)
    const now = Date.now()
    if (now - last < 280) {
      const w = wx.getWindowInfo(),
        p = this.data.p
      const shown = stageWidth(aspect(p), this.data.hide)
      this.setData({
        panX: 0,
        panY: 0,
        zoom:
          this.data.zoom > 1
            ? 1
            : Math.min(
                4,
                Math.max(
                  1.5,
                  ((p.turn % 2 ? p.height : p.width) * p.crop.w) / (shown * w.pixelRatio),
                ),
              ),
      })
      last = 0
    } else {
      last = now
      timer = setTimeout(
        () =>
          this.setData(
            { hide: !this.data.hide, ...fit(this.data.p, !this.data.hide) },
            () => {
              if (!this.data.hide && this.data.showInfo) this.histogram()
            },
          ),
        280,
      )
    }
  },
  share() {
    cancelTap()
    return shareImage(this.data.p.path)
  },
  hold() {
    if (moved || gesture?.span) return
    cancelTap()
    held = true
    this.setData({ original: true })
  },
  start(e: Tap) {
    if (e.touches.length === 1) {
      pinched = held = moved = false
      if (timer !== undefined) clearTimeout(timer)
    } else {
      pinched = moved = true
      cancelTap()
      if (held) this.setData({ original: false })
      held = false
    }
    const { zoom, panX, panY } = this.data
    gesture = { ...points(e), zoom, panX, panY }
  },
  motion(e: Tap) {
    if (held || !gesture || !e.touches.length) return
    const { x, y, span } = points(e)
    const dx = x - gesture.x,
      dy = y - gesture.y
    if (!moved && Math.hypot(dx, dy) < 8) return
    moved = true
    cancelTap()
    if (!gesture.span && gesture.zoom === 1) return
    const zoom = gesture.span
      ? Math.max(1, Math.min(4, (gesture.zoom * span) / gesture.span))
      : gesture.zoom
    const ratio = aspect(this.data.p)
    const width = stageWidth(ratio, this.data.hide)
    const bound = (n: number, size: number) => {
      const max = (size * (zoom - 1)) / 2
      return Math.min(max, Math.max(-max, n))
    }
    const scale = zoom / gesture.zoom
    this.setData({
      zoom,
      panX: bound(gesture.panX * scale + dx, width),
      panY: bound(gesture.panY * scale + dy, width / ratio),
    })
  },
  release(e: Tap) {
    if (held) this.setData({ original: false })
    if (e.touches.length) {
      const { zoom, panX, panY } = this.data
      gesture = { ...points(e), zoom, panX, panY }
      moved = true
      return
    }
    const start = gesture
    gesture = undefined
    const end = e.changedTouches[0]
    if (!start || held || pinched || start.span || start.zoom !== 1 || !end) return
    const dx = end.clientX - start.x,
      dy = end.clientY - start.y
    if (Math.abs(dx) < 45 || Math.abs(dx) < Math.abs(dy) * 1.5) return
    moved = true
    cancelTap()
    const i = this.data.index + (dx < 0 ? 1 : -1)
    if (i < 0 || i >= this.data.photos.length) return
    this.select(i)
    if (!this.data.hide && this.data.showInfo) this.histogram()
  },
  cancel() {
    gesture = undefined
    moved = true
    cancelTap()
    this.setData({ original: false })
  },
  back() {
    wx.navigateBack()
  },
})
