import { db, queue, inset, theme, Tap, Input, ds, prompt, toast } from '../../services/store'
import { node, draw, output } from '../../services/canvas'
import { choose, read, fs, local, permission, save } from '../../services/media'
import {
  Photo,
  Style,
  Layout,
  frames,
  layouts,
  labels,
  crops,
  captions,
  marks,
  positions,
  defaults,
} from '../../core/types'
import { brands } from '../../core/brands'
import { plan, Scene } from '../../core/canvasRenderer'
import { rotate, crop } from '../../core/geometry'
import { swap, Layer } from '../../core/collage'
import { filename } from '../../core/naming'
type Job = { scene: Scene; name: string; status: string }
let revision = 0,
  paused = false,
  jobs: Job[] = []
Page({
  data: {
    ...inset(),
    theme: theme(),
    list: [] as Photo[],
    index: 0,
    t: defaults,
    override: false,
    mode: 0,
    kind: 'auto' as Layout,
    horizontal: false,
    layers: [] as Partial<Layer>[],
    tab: 0,
    sheet: '',
    stage: 0,
    stages: ['', '#ffffff', '#878787', '#101112'],
    frames: labels(frames),
    layouts: labels(layouts),
    crops,
    captions,
    marks,
    positions,
    brands: ['自动', ...brands],
    papers: ['#ffffff', '#181818', '#f6efdd', '#324541'],
    presets: [] as string[],
    width: 0,
    height: 0,
    error: '',
    format: 'jpg' as 'jpg' | 'png',
    limit: 2048,
    quality: 92,
    template: '{name}-{border}-{index}',
    running: false,
    paused: false,
    done: 0,
    failed: [] as number[],
    results: [] as string[],
    total: 0,
    frameName: '',
    moving: -1,
  },
  onShow() {
    this.setData({
      list: queue(),
      theme: theme(),
      index: 0,
      presets: db.state.presets.map((p) => p.name),
    })
    this.refresh()
  },
  onReady() {
    this.preview()
  },
  onUnload() {
    paused = true
    revision++
    jobs = []
  },
  scene(): Scene {
    const { list, index, mode, kind, horizontal, layers, t } = this.data
    return {
      photos: mode ? list : [list[index]],
      style: t,
      kind: mode ? kind : undefined,
      horizontal,
      layers,
    }
  },
  refresh() {
    const p = this.data.list[this.data.index]
    if (!p) return
    const override = !this.data.mode && !!p.override,
      t = override ? p.override! : db.state.style
    this.setData({ t, override, frameName: frames[t.frame] }, () => this.preview())
  },
  async preview() {
    const serial = ++revision
    if (!this.data.list.length) return
    const s = this.scene(),
      r = plan(s).height / 1000,
      w = wx.getWindowInfo(),
      width = Math.min(
        w.windowWidth * 0.98,
        (w.windowHeight * (w.windowHeight <= 700 ? 0.285 : 0.365)) / r,
      )
    this.setData({ width, height: width * r, error: '' })
    try {
      const c = await node('preview')
      if (serial === revision)
        await draw(
          c,
          s,
          Math.min(1440, Math.ceil(Math.max(width, width * r) * w.pixelRatio)),
          () => serial === revision,
        )
    } catch {
      if (serial === revision) this.setData({ error: '预览失败，点击重试或检查图片' })
    }
  },
  edit(patch: Partial<Style>) {
    const { list, index, override } = this.data,
      t = { ...this.data.t, ...patch }
    if (override) {
      list[index].override = t
      db.update([list[index].id], { override: t })
      this.setData({ list })
    } else {
      db.state.style = t
      db.save()
    }
    this.refresh()
  },
  scope() {
    const { list, index, override } = this.data,
      p = list[index]
    const value = override ? undefined : { ...db.state.style }
    db.update([p.id], { override: value })
    if (value) p.override = value
    else delete p.override
    this.setData({ list })
    this.refresh()
  },
  pick(e: Tap) {
    const { i, k } = ds(e),
      { moving, list } = this.data
    if (k === 'index' && moving >= 0 && this.data.mode) {
      this.setData({ list: swap(list, moving, +i), moving: -1 })
      this.preview()
      return
    }
    this.setData({ [k]: i, ...(k === 'kind' || k === 'mode' ? { moving: -1 } : {}) })
    if (['mode', 'kind', 'index', 'horizontal'].includes(k)) this.refresh()
  },
  move() {
    this.setData({ moving: this.data.moving < 0 ? this.data.index : -1 })
  },
  layer(e: Tap) {
    const { index, layers } = this.data,
      g = plan(this.scene()).grid!,
      cell = g.cells[index],
      k = String(ds(e).k)
    if (k === 'z') cell.z = Math.max(...g.cells.map((q) => q.z)) + 1
    else if (k === 'angle') cell.angle = (cell.angle + 90) % 360
    else if (k === 'size') {
      cell.w *= +ds(e).v
      cell.h *= +ds(e).v
    } else if (k === 'x' || k === 'y') cell[k] = Math.min(900, Math.max(0, cell[k] + Number(ds(e).v)))
    while (layers.length < index) layers.push({})
    layers[index] = cell
    this.setData({ layers })
    this.preview()
  },
  transform(e: Input) {
    const { list, index } = this.data,
      p = list[index]
    const updated = e.currentTarget.dataset.k === 'rotate' ? rotate(p) : crop(p, +e.detail.value)
    db.update([p.id], updated)
    list[index] = updated
    this.setData({ list })
    this.preview()
  },
  setting(e: Tap) {
    const { k, v } = ds(e)
    this.edit({ [k]: v })
    if (this.data.sheet === 'frames') this.setData({ sheet: '' })
  },
  field(e: Input) {
    const k = e.currentTarget.dataset.k,
      v = e.detail.value
    if (['limit', 'quality', 'template'].includes(k)) this.setData({ [k]: k === 'template' ? v : +v })
    else if (k === 'brand') this.edit({ brand: brands[+v - 1] || '' })
    else this.edit({ [k]: ['margin', 'position', 'opacity', 'zoom'].includes(k) ? +v : v })
  },
  async png() {
    try {
      const [path] = await choose(1)
      if (!path) return
      const bytes = read(path)
      if (new Uint8Array(bytes)[0] !== 137 || (await wx.getImageInfo({ src: path })).type !== 'png')
        return toast('请选择透明 PNG')
      const png = local('mark-' + Date.now() + '.png')
      fs.writeFileSync(png, bytes)
      this.edit({ png })
    } catch {
      toast('PNG 导入失败')
    }
  },
  preset() {
    prompt('模板名称', (name) => {
      db.preset(name, this.data.t)
      this.setData({ presets: db.state.presets.map((p) => p.name) })
    })
  },
  apply(e: Tap) {
    this.edit(db.state.presets[+ds(e).i].style)
  },
  show() {
    this.setData({
      sheet: 'output',
      failed: [],
      results: [],
      done: 0,
      paused: false,
      total: this.data.mode ? 1 : this.data.list.length,
    })
  },
  close() {
    if (!this.data.running) this.setData({ sheet: '' })
  },
  noop() {},
  pause() {
    paused = true
    this.setData({ paused: true })
  },
  async run(e: Tap) {
    if (this.data.running) return
    const { format, template, mode, list, quality, limit } = this.data,
      k = ds(e).k
    if (k === 'start') {
      const scenes: Scene[] = mode
        ? [this.scene()]
        : list.map((p) => ({ photos: [p], style: p.override || db.state.style }))
      jobs = scenes.map((scene, i) => ({
        scene,
        name: filename(template, scene.photos[0], scene.style.frame, i, format),
        status: '等待',
      }))
    } else if (k === 'retry') jobs[+ds(e).i].status = '等待'
    paused = false
    this.setData({ running: true, paused: false })
    try {
      if (!(await permission())) return
      for (const job of jobs) {
        if (paused) break
        if (job.status !== '等待') continue
        try {
          await save(await output(job.scene, limit, format, quality / 100), job.name)
          job.status = '完成'
        } catch {
          job.status = '失败'
        }
        this.setData({
          results: jobs.map((j) => j.name + ' · ' + j.status),
          done: jobs.filter((j) => j.status === '完成').length,
          failed: jobs.map((j, i) => (j.status === '失败' ? i : -1)).filter((i) => i >= 0),
        })
      }
      toast(paused ? '已暂停' : this.data.failed.length ? '部分失败，可逐项重试' : '已保存至相册')
    } catch {
      toast('请检查相册权限')
    } finally {
      this.setData({ running: false, paused })
    }
  },
})
