import { views, resolveDevice } from '../../core/deviceRegistry'
import { availableBodies } from '../../services/deviceBodies'
import { listLuts, importLutFromFile, deleteLut, LutEntry } from '../../services/luts'
import { defaultColor, ColorAdjust } from '../../core/lut'
import { open, db, queue, inset, theme, Tap, Input, ds, prompt, toast } from '../../services/store'
import { node, draw, output, previewSize } from '../../services/canvas'
import {
  choose,
  read,
  fs,
  local,
  permission,
  save,
  prepareImage,
  discardImage,
  shareImage,
} from '../../services/media'
import {
  Photo,
  Style,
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
import { studioDefaults, Placement } from '../../core/catalog'
import { usageMark, usageMarkTone, usageResetToneSession } from '../../services/usage'
let repaint: Awaited<ReturnType<typeof draw>>
function canvasPoint(point: WechatMiniprogram.TouchCanvasDetail | WechatMiniprogram.TouchDetail) {
  return 'x' in point ? point : { x: point.clientX, y: point.clientY }
}
let drag: { x: number; y: number; cell: Layer; dx: number; dy: number } | undefined
let shared = ''
type Job = { scene: Scene; name: string; status: string; path?: string }
let revision = 0,
  paused = false,
  outputRecorded = false,
  jobs: Job[] = []
function hasColorChanges(c: ColorAdjust): boolean {
  return (
    !!c.lutId ||
    Math.abs(c.exposure) > 1e-4 ||
    Math.abs(c.contrast) > 1e-4 ||
    Math.abs(c.highlights) > 1e-4 ||
    Math.abs(c.shadows) > 1e-4 ||
    Math.abs(c.temp) > 1e-4 ||
    Math.abs(c.tint) > 1e-4 ||
    Math.abs(c.vibrance) > 1e-4 ||
    Math.abs(c.saturation) > 1e-4
  )
}
const borderGroups = ['全部', '经典', '胶片', '创意', '设备'] as const
const colorParams = [
  { key: 'exposure', label: '曝光', min: -20, max: 20, ev: true },
  { key: 'contrast', label: '对比度', min: -100, max: 100, ev: false },
  { key: 'highlights', label: '高光', min: -100, max: 100, ev: false },
  { key: 'shadows', label: '阴影', min: -100, max: 100, ev: false },
  { key: 'temp', label: '色温', min: -100, max: 100, ev: false },
  { key: 'tint', label: '色调', min: -100, max: 100, ev: false },
  { key: 'vibrance', label: '自然饱和度', min: -100, max: 100, ev: false },
  { key: 'saturation', label: '饱和度', min: -100, max: 100, ev: false },
] as const
const borderCatalog = [
  { key: 'brand', name: frames.brand, subtitle: '厂商徽标与参数', group: '经典' },
  { key: 'polaroid', name: frames.polaroid, subtitle: '经典厚底相纸', group: '经典' },
  { key: 'film-scan', name: frames['film-scan'], subtitle: '35mm 片轨边码', group: '胶片' },
  { key: 'journey', name: frames.journey, subtitle: '车窗舷窗取景', group: '创意' },
  { key: 'camera-flip', name: frames['camera-flip'], subtitle: '机身屏幕实拍', group: '设备' },
  { key: 'solid', name: frames.solid, subtitle: '极简均匀卡纸', group: '经典' },
  { key: 'none', name: frames.none, subtitle: '满幅原图直出', group: '经典' },
  { key: 'floating', name: frames.floating, subtitle: '柔焦底衬浮影', group: '经典' },
  { key: 'film', name: frames.film, subtitle: '上下齿孔电影感', group: '胶片' },
  { key: 'poster', name: frames.poster, subtitle: '展览大图排版', group: '胶片' },
  { key: 'fuji-recipe', name: frames['fuji-recipe'], subtitle: '胶片模拟参数卡', group: '胶片' },
  { key: 'travel', name: frames.travel, subtitle: '邮戳明信片', group: '创意' },
  { key: 'torn', name: frames.torn, subtitle: '手作毛边纸纹', group: '创意' },
  { key: 'popout', name: frames.popout, subtitle: '主体跃出边框', group: '创意' },
]
Page({
  data: {
    ...inset(),
    theme: theme(),
    list: [] as Photo[],
    index: 0,
    t: defaults,
    override: false,
    ...studioDefaults,
    placements: {} as Record<string, Placement>,
    x: 0,
    y: 0,
    layers: [] as Partial<Layer>[],
    tab: 0,
    sheet: '',
    stages: ['', '#ffffff', '#878787', '#101112'],
    frames: borderCatalog,
    featuredFrames: borderCatalog.slice(0, 6),
    visibleFrames: borderCatalog,
    borderGroups,
    borderGroup: '全部',
    layouts: labels(layouts),
    crops,
    captions,
    marks,
    positions,
    brands: ['自动', ...brands],
    papers: ['#ffffff', '#181818', '#f6efdd', '#324541'],
    presets: [] as string[],
    stageHeight: 0,
    width: 0,
    height: 0,
    error: '',
    running: false,
    paused: false,
    done: 0,
    failed: [] as number[],
    saved: [] as number[],
    results: [] as string[],
    total: 0,
    frameName: '',
    bodyNames: [] as string[],
    bodyLabels: [] as string[],
    bodyIndex: 0,
    bodyLabel: '',
    missing: '',
    moving: -1,
    luts: [] as LutEntry[],
    colorParams,
    colorParam: 0,
    color: { ...defaultColor } as ColorAdjust,
    colorSliderVal: 0,
    colorSliderLabel: '0',
    studio: 'export' as 'export' | 'color',
  },
  onLoad(options?: Record<string, string | undefined>) {
    if (options?.studio === 'color') {
      this.setData({ studio: 'color', mode: 0 })
    }
  },
  onShow() {
    const restored = db.studio(queue())
    this.setData({
      ...restored,
      ...(this.data.studio === 'color' ? { mode: 0 } : {}),
      theme: theme(),
      moving: -1,
      presets: db.state.presets.map((p) => p.name),
      luts: listLuts(),
    })
    this.refresh()
  },
  persist() {
    const {
      mode,
      kind,
      horizontal,
      stage,
      format,
      limit,
      quality,
      template,
      keepExif,
      list,
      layers,
      index,
      placements,
    } = this.data
    db.state.draft = {
      mode,
      kind,
      horizontal,
      stage,
      format,
      limit,
      quality,
      template,
      keepExif,
      current: list[index]?.id || '',
      slots: list.map(({ id }, i) => ({
        id,
        layer: layers[i] || {},
        ...(placements[id] ? { placement: placements[id] } : {}),
      })),
    }
    db.save()
  },
  resetDraft() {
    wx.showModal({
      title: '重置草稿？',
      content: '清除全局样式、全部逐图覆写、拼图及输出设置。保留图库、队列和已存模板。',
      success: (r) => {
        if (!r.confirm) return
        const saved = db.resetDraft()
        this.setData({ tab: 0, sheet: '' })
        this.onShow()
        if (saved) toast('草稿已重置')
      },
    })
  },
  resetCollage() {
    const list = queue()
    this.setData({
      list,
      index: 0,
      layers: list.map(() => ({})),
      placements: {},
      kind: 'auto',
      horizontal: false,
      moving: -1,
    })
    this.persist()
    this.refresh()
  },
  goGallery() {
    wx.reLaunch({ url: '/pages/gallery/gallery' })
  },
  dropCurrent() {
    const photo = this.data.list[this.data.index]
    if (!photo) return
    db.update([photo.id], { queue: false })
    const next = queue()
    this.setData({
      list: next,
      index: Math.max(0, Math.min(this.data.index, next.length - 1)),
    })
    this.persist()
    this.refresh()
    toast('已移出导出队列')
  },
  onReady() {
    this.preview()
  },
  onHide() {
    this.dragEnd()
    usageResetToneSession()
  },
  onUnload() {
    drag = undefined
    repaint = undefined
    this.clearShare()
    paused = true
    outputRecorded = false
    usageResetToneSession()
    revision++
    jobs = []
  },
  scene(): Scene {
    const { list, index, mode, kind, horizontal, layers, t } = this.data
    return {
      photos: mode ? list.map((p) => ({ ...p, ...this.data.placements[p.id] })) : [list[index]],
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
    if (t.frame === 'camera-flip') {
      try {
        const local = availableBodies()
        const choices = [...local.filter((b) => b.isCustom), ...views]
        const { label, missing } = resolveDevice(
          (this.data.mode ? this.data.list[0] : p).meta.model,
          t.deviceView,
          local,
        )
        this.setData({
          bodyNames: ['', ...choices.map((v) => v.name)],
          bodyLabels: [
            '自动识别',
            ...choices.map((v) => v.label + (local.some((b) => b.name === v.name) ? ' · 已装' : '')),
          ],
          bodyIndex: choices.findIndex((v) => v.name === t.deviceView) + 1,
          bodyLabel: (t.deviceView ? '' : '自动 · ') + label,
          missing,
        })
      } catch {
        toast('设备索引异常，请检查素材库')
      }
    }
    const color: ColorAdjust = { ...defaultColor, ...(t.color || {}) }
    const pMeta = colorParams[this.data.colorParam] || colorParams[0]
    const rawVal = Number((color as unknown as Record<string, number>)[pMeta.key] || 0)
    const colorSliderVal = pMeta.ev ? Math.round(rawVal * 10) : Math.round(rawVal)
    const colorSliderLabel = pMeta.ev
      ? `${rawVal >= 0 ? '+' : ''}${rawVal.toFixed(1)} EV`
      : `${rawVal > 0 ? '+' : ''}${Math.round(rawVal)}`
    this.setData(
      { t, override, frameName: frames[t.frame], color, colorSliderVal, colorSliderLabel },
      () => this.preview(),
    )
  },
  pickLut(e: Tap) {
    const id = String(ds(e).id || '')
    const color: ColorAdjust = { ...defaultColor, ...(this.data.t.color || {}), lutId: id }
    if (id && !color.lutStrength) color.lutStrength = 100
    this.edit({ color })
    if (hasColorChanges(color)) {
      const key = this.data.override ? this.data.list[this.data.index]?.id || 'single' : 'global'
      usageMarkTone(key)
    }
  },
  importLut() {
    wx.chooseMessageFile({
      count: 1,
      type: 'file',
      extension: ['cube'],
      success: (res) => {
        const file = res.tempFiles?.[0]
        if (!file) return
        try {
          const entry = importLutFromFile(file.path, file.name, file.size)
          this.setData({ luts: listLuts() })
          const color: ColorAdjust = {
            ...defaultColor,
            ...(this.data.t.color || {}),
            lutId: entry.id,
            lutStrength: 100,
          }
          this.edit({ color })
          const key = this.data.override
            ? this.data.list[this.data.index]?.id || 'single'
            : 'global'
          usageMarkTone(key)
          toast('已导入滤镜：' + entry.name)
        } catch (err) {
          toast((err as Error)?.message || '滤镜导入失败，请检查 .cube 文件')
        }
      },
    })
  },
  removeLut() {
    const id = this.data.color.lutId
    if (!id) return
    const next = deleteLut(id)
    this.setData({ luts: next })
    const color: ColorAdjust = { ...defaultColor, ...(this.data.t.color || {}), lutId: '' }
    this.edit({ color })
    toast('已删除滤镜')
  },
  resetColor() {
    this.edit({ color: { ...defaultColor } })
    const key = this.data.override ? this.data.list[this.data.index]?.id || 'single' : 'global'
    usageResetToneSession(key)
    toast('已重置调色')
  },
  pickColorParam(e: Tap) {
    const idx = +ds(e).i || 0
    const pMeta = colorParams[idx] || colorParams[0]
    const rawVal = Number((this.data.color as unknown as Record<string, number>)[pMeta.key] || 0)
    this.setData({
      colorParam: idx,
      colorSliderVal: pMeta.ev ? Math.round(rawVal * 10) : Math.round(rawVal),
      colorSliderLabel: pMeta.ev
        ? `${rawVal >= 0 ? '+' : ''}${rawVal.toFixed(1)} EV`
        : `${rawVal > 0 ? '+' : ''}${Math.round(rawVal)}`,
    })
  },
  colorChanging(e: Input) {
    const k = e.currentTarget.dataset.k
    const val = +e.detail.value
    if (k === 'lutStrength') {
      this.setData({ 'color.lutStrength': val })
    } else {
      const pMeta = colorParams[this.data.colorParam] || colorParams[0]
      const v = pMeta.ev ? val / 10 : val
      this.setData({
        colorSliderVal: val,
        colorSliderLabel: pMeta.ev
          ? `${v >= 0 ? '+' : ''}${v.toFixed(1)} EV`
          : `${v > 0 ? '+' : ''}${Math.round(v)}`,
      })
    }
  },
  colorSlide(e: Input) {
    const k = e.currentTarget.dataset.k
    const val = +e.detail.value
    const cur: ColorAdjust = { ...defaultColor, ...(this.data.t.color || {}) }
    if (k === 'lutStrength') {
      cur.lutStrength = val
    } else {
      const pMeta = colorParams[this.data.colorParam] || colorParams[0]
      ;(cur as unknown as Record<string, number>)[pMeta.key] = pMeta.ev ? val / 10 : val
    }
    this.edit({ color: cur })
    if (hasColorChanges(cur)) {
      const key = this.data.override ? this.data.list[this.data.index]?.id || 'single' : 'global'
      usageMarkTone(key)
    }
  },
  selectBody(e: Input) {
    this.edit({ deviceView: this.data.bodyNames[+e.detail.value] })
  },
  importBody() {
    open('devices', this.data.missing)
  },
  async preview() {
    repaint = undefined
    const serial = ++revision
    if (!this.data.list.length) return
    const s = this.scene(),
      geometry = plan(s),
      { stageHeight, width, height, limit } = previewSize(geometry.height / 1000)
    const cell = geometry.grid?.cells[this.data.index]
    this.setData({
      width,
      height,
      stageHeight,
      error: '',
      x: Math.round(cell?.x || 0),
      y: Math.round(cell?.y || 0),
    })
    try {
      const c = await node('preview')
      if (serial !== revision) return
      const redraw = await draw(c, s, limit, () => serial === revision)
      if (serial === revision && s.kind === 'freeform') repaint = redraw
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
      this.persist()
      this.preview()
      return
    }
    this.setData({ [k]: i, ...(k === 'kind' || k === 'mode' ? { moving: -1 } : {}) })
    if (k !== 'tab' && k !== 'sheet') this.persist()
    if (['mode', 'kind', 'index', 'horizontal'].includes(k)) this.refresh()
  },
  move() {
    this.setData({ moving: this.data.moving < 0 ? this.data.index : -1 })
  },
  dragStart(e: Tap | WechatMiniprogram.TouchCanvas) {
    const { mode, kind, width, index } = this.data
    if (drag) this.dragEnd()
    if (!mode || kind !== 'freeform' || !width || e.touches.length !== 1) {
      drag = undefined
      return
    }
    const { grid, photo } = plan(this.scene())
    const { x, y } = canvasPoint(e.touches[0])
    drag = { x, y, cell: grid!.cells[index], dx: 1e6 / width / photo.w, dy: 1e6 / width / photo.h }
  },
  dragMove(e: Tap | WechatMiniprogram.TouchCanvas) {
    if (!drag || e.touches.length !== 1) return
    const { x, y } = canvasPoint(e.touches[0])
    this.position(drag.cell.x + (x - drag.x) * drag.dx, drag.cell.y + (y - drag.y) * drag.dy)
  },
  dragEnd() {
    if (drag) this.persist()
    drag = undefined
  },
  slide(e: Input) {
    const value = +e.detail.value
    this.position(
      e.currentTarget.dataset.k === 'x' ? value : this.data.x,
      e.currentTarget.dataset.k === 'y' ? value : this.data.y,
    )
    if (e.type === 'change') this.persist()
  },
  position(x: number, y: number) {
    const { layers, index } = this.data
    const bound = (n: number) => Math.round(Math.min(900, Math.max(0, n)))
    x = bound(x)
    y = bound(y)
    layers[index] = { ...layers[index], x, y }
    this.setData({ layers, x, y })
    if (repaint) repaint(layers)
    else this.preview()
  },
  resetLayer() {
    const { layers, placements, index, list } = this.data
    layers[index] = {}
    delete placements[list[index].id]
    this.setData({ layers, placements })
    this.persist()
    this.preview()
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
    } else if (k === 'x' || k === 'y')
      cell[k] = Math.min(900, Math.max(0, cell[k] + Number(ds(e).v)))
    layers[index] = cell
    this.setData({ layers })
    this.persist()
    this.preview()
  },
  transform(e: Input) {
    const { list, index } = this.data,
      p = this.data.mode ? this.scene().photos[index] : list[index]
    const isRotate = e.currentTarget.dataset.k === 'rotate'
    const updated = isRotate ? rotate(p) : crop(p, +e.detail.value)
    const cropChanged =
      !isRotate &&
      (p.crop.x !== updated.crop.x ||
        p.crop.y !== updated.crop.y ||
        p.crop.w !== updated.crop.w ||
        p.crop.h !== updated.crop.h)
    if (this.data.mode) {
      const { turn, crop, ratio } = updated
      this.setData({ placements: { ...this.data.placements, [p.id]: { turn, crop, ratio } } })
      this.persist()
      if (cropChanged) usageMark('crop')
      return this.preview()
    }
    db.update([p.id], updated)
    list[index] = updated
    this.setData({ list })
    if (cropChanged) usageMark('crop')
    this.preview()
  },
  setting(e: Tap) {
    const { k, v } = ds(e)
    this.edit({ [k]: v })
    if (this.data.sheet === 'frames') this.setData({ sheet: '' })
  },
  pickBorderGroup(e: Tap) {
    const group = String(ds(e).g || '全部')
    this.setData({
      borderGroup: group,
      visibleFrames:
        group === '全部' ? borderCatalog : borderCatalog.filter((f) => f.group === group),
    })
  },
  field(e: Input) {
    const k = e.currentTarget.dataset.k,
      v = e.detail.value
    if (['limit', 'quality', 'template'].includes(k)) {
      this.setData({ [k]: k === 'template' ? v : +v })
      this.persist()
    } else if (k === 'brand') this.edit({ brand: brands[+v - 1] || '' })
    else this.edit({ [k]: ['margin', 'position', 'opacity', 'zoom'].includes(k) ? +v : v })
  },
  async png() {
    try {
      const [path] = await choose(1)
      if (!path) return
      const info = await wx.getImageInfo({ src: path })
      if (info.type !== 'png') return toast('请选择透明 PNG')
      if (info.width * info.height > 16000000) return toast('PNG 请限制在 1600 万像素内')
      const bytes = read(path)
      if (bytes.byteLength > 10 * 1024 * 1024) return toast('PNG 请限制在 10 MiB 内')
      if (new Uint8Array(bytes)[0] !== 137) return toast('请选择透明 PNG')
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
      saved: [],
      results: [],
      done: 0,
      paused: false,
      total: this.data.mode ? 1 : this.data.list.length,
    })
  },
  clearShare() {
    if (shared) discardImage(shared)
    shared = ''
  },
  share(e: Tap) {
    const job = jobs[+ds(e).i]
    if (!job?.path || this.data.running) return
    this.clearShare()
    if (this.data.keepExif && this.data.format === 'jpg') {
      try {
        const path = prepareImage(job.path, 'share.jpg', job.scene.photos[0].meta)
        if (path !== job.path) shared = path
      } catch {}
    }
    return shareImage(shared || job.path)
  },
  close() {
    this.clearShare()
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
    if (!list.length) return toast('请先选择照片')
    if (k === 'start') {
      outputRecorded = false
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
          const path = await output(job.scene, limit, format, quality / 100)
          await save(
            path,
            job.name,
            this.data.keepExif && format === 'jpg' ? job.scene.photos[0].meta : undefined,
          )
          job.path = path
          job.status = '完成'
          if (!outputRecorded) {
            outputRecorded = true
            if (mode) {
              usageMark('collage', this.data.kind)
            } else {
              const uniqueFrames = new Set(jobs.map((j) => j.scene.style.frame))
              const category = uniqueFrames.size === 1 ? [...uniqueFrames][0] : 'mixed'
              usageMark('export', category)
            }
          }
        } catch {
          job.status = '失败'
        }
        this.setData({
          results: jobs.map((j) => j.name + ' · ' + j.status),
          done: jobs.filter((j) => j.status === '完成').length,
          saved: jobs.map((j, i) => (j.path ? i : -1)).filter((i) => i >= 0),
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
