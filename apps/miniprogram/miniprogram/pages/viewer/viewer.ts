import { db, basePhoto, inset, Tap, ds, toast } from '../../services/store'
import { aspect, crop, rotate } from '../../core/geometry'
import { brandData } from '../../core/brands'
import { crops, params, Photo } from '../../core/types'
import { load, node } from '../../services/canvas'
let timer: number | undefined,
  last = 0,
  held = false
function fit(p: Photo) {
  const r = aspect(p),
    w = wx.getWindowInfo(),
    width = Math.min(w.windowWidth, r * w.windowHeight * 0.49)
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
    p: basePhoto(),
    photos: [] as Photo[],
    index: 0,
    info: '',
    logo: '',
    zoom: 1,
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
    this.select(
      Math.max(
        0,
        db.state.photos.findIndex((p) => p.id === q.id),
      ),
    )
  },
  onReady() {
    this.histogram()
  },
  onUnload() {
    if (timer !== undefined) clearTimeout(timer)
  },
  select(index: number) {
    const photos = db.state.photos,
      p = photos[index]
    this.setData({
      photos,
      p,
      index,
      info: params(p.meta),
      logo: brandData(p.meta.make || '')?.image || '',
      zoom: 1,
      ...fit(p),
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
    this.change({ stars: this.data.p.stars === n ? 0 : n })
  },
  tool(e: Tap) {
    const { p, cut, compare, showInfo } = this.data
    switch (ds(e).k) {
      case 'flag':
        return this.change({ flag: p.flag === 1 ? 0 : 1 })
      case 'reject':
        return this.change({ flag: p.flag === -1 ? 0 : -1 })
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
    this.change(crop(this.data.p, +ds(e).i))
  },
  tap() {
    if (held) {
      held = false
      return
    }
    if (timer !== undefined) clearTimeout(timer)
    const now = Date.now()
    if (now - last < 280) {
      const w = wx.getWindowInfo(),
        p = this.data.p
      const shown = Math.min(w.windowWidth, aspect(p) * w.windowHeight * 0.49)
      this.setData({
        zoom:
          this.data.zoom > 1
            ? 1
            : Math.min(
                6,
                Math.max(1.5, ((p.turn % 2 ? p.height : p.width) * p.crop.w) / (shown * w.pixelRatio)),
              ),
      })
      last = 0
    } else {
      last = now
      timer = setTimeout(
        () =>
          this.setData({ hide: !this.data.hide }, () => {
            if (!this.data.hide && this.data.showInfo) this.histogram()
          }),
        280,
      )
    }
  },
  hold() {
    held = true
    this.setData({ original: true })
  },
  release() {
    this.setData({ original: false })
  },
  start() {
    held = false
  },
  back() {
    wx.navigateBack()
  },
})
