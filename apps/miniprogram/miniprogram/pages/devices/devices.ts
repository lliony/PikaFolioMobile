import { ds, inset, Input, Tap, theme, toast } from '../../services/store'
import { backup, chooseBody, choosePackage, inventory, makeId, update } from '../../services/deviceBodies'
import { MiB, singleBody, Stored, used } from '../../core/deviceBodies'
import { installable, ScreenRect } from '../../core/deviceRegistry'

const fields = ['x', 'y', 'w', 'h', 'radius'] as const
const targets = ['自定义私有机身', ...installable.map((v) => v.label)]
const brands = ['全部', '已装', '私有', ...new Set(installable.map((v) => v.brand))]
const initial = { x: 0.1, y: 0.1, w: 0.8, h: 0.8, radius: 0 }
const percent = (r: ScreenRect) => fields.map((k) => String(Math.round(r[k] * 1000000) / 10000))
const selected = (i: number) => installable[i - 1]
type Row = { name: string; label: string; brand: string; installed: boolean; note: string }
let photo: Awaited<ReturnType<typeof chooseBody>> | undefined
let rows: Stored[] = []
Page({
  data: {
    ...inset(),
    theme: theme(),
    busy: false,
    brands,
    brand: 0,
    query: '',
    list: [] as Row[],
    count: 0,
    space: '0',
    target: 0,
    targets,
    privateName: '',
    phone: false,
    fields: ['左 X', '上 Y', '宽 W', '高 H', '圆角'],
    values: percent(initial),
    path: '',
    warning: '',
    frameStyle: '',
    screenStyle: '',
    focus: '',
  },
  onLoad(options: Record<string, string | undefined>) {
    const focus = installable.find((v) => v.name === options.id)
    this.setData({ focus: focus?.name || '', target: focus ? installable.indexOf(focus) + 1 : 0 })
    this.refresh()
  },
  onUnload() {
    photo = undefined
    rows = []
  },
  back() {
    wx.navigateBack()
  },
  refresh() {
    try {
      rows = inventory()
    } catch {
      toast('无法读取机身库，已保留原文件')
      return
    }
    this.setData({ count: rows.length, space: (used(rows) / MiB).toFixed(2) })
    this.filter()
  },
  filter() {
    const { brand, query, focus } = this.data
    const installed = new Map(rows.map((b) => [b.name, b]))
    const list = [...rows.filter((b) => b.isCustom).map((b) => ({ ...b, brand: '私有' })), ...installable]
      .filter(
        (v) =>
          (!brand || (brand === 1 ? installed.has(v.name) : brands[brand] === v.brand)) &&
          (v.label + ' ' + v.brand + ' ' + v.name).toLowerCase().includes(query.trim().toLowerCase()),
      )
      .map(({ name, label, brand }) => {
        const b = installed.get(name)
        return {
          name,
          label,
          brand,
          installed: !!b,
          note: b
            ? [b.isCustom ? '仅本机' : '已装', Math.ceil(b.bytes / 1024) + ' KB', b.warning]
                .filter(Boolean)
                .join(' · ')
            : '未安装',
        }
      })
    const i = list.findIndex((v) => v.name === focus)
    if (i > 0) list.unshift(...list.splice(i, 1))
    this.setData({ list })
  },
  search(e: Input) {
    this.setData({ query: e.detail.value })
    this.filter()
  },
  brandChange(e: Input) {
    this.setData({ brand: +e.detail.value })
    this.filter()
  },
  async run(action: () => Promise<void>) {
    if (this.data.busy) return
    this.setData({ busy: true })
    try {
      await action()
    } catch (e) {
      if (!String((e as { errMsg?: string })?.errMsg).includes('cancel'))
        wx.showModal({
          title: '未能完成操作',
          content: e instanceof Error && !/[\\/]/.test(e.message) ? e.message : '请检查文件和可用空间后重试',
          showCancel: false,
        })
    } finally {
      this.setData({ busy: false })
    }
  },
  backup() {
    return this.run(backup)
  },
  batch() {
    return this.run(async () => {
      const { items, total, replaced } = await choosePackage()
      if (!items.length) throw Error('素材包中没有可导入的视图')
      const warnings = items.filter((b) => b.warning).length
      if (
        !(
          await wx.showModal({
            title: '确认导入素材包',
            content:
              '共 ' +
              items.length +
              ' 个视图，替换 ' +
              replaced +
              ' 个。导入后占用 ' +
              (total / MiB).toFixed(2) +
              ' MiB。无透明通道 ' +
              warnings +
              ' 个。',
            confirmText: '导入',
          })
        ).confirm
      )
        return
      await update(items)
      this.refresh()
      toast('已导入 ' + items.length + ' 个视图')
    })
  },
  remove(e: Tap) {
    return this.run(async () => {
      const b = rows.find((b) => b.name === ds(e).name)
      if (
        !b ||
        !(
          await wx.showModal({
            title: '删除机身？',
            content: b.label + ' 将从本机移除，相关草稿会使用通用机身。',
            confirmText: '删除',
          })
        ).confirm
      )
        return
      await update([], b.name)
      this.refresh()
      toast('已删除')
    })
  },
  choose(e: Tap) {
    return this.run(async () => {
      const name = ds(e).name
      const target = name ? installable.findIndex((v) => v.name === name) + 1 : this.data.target
      const file = await chooseBody()
      photo = file
      const ratio = file.width / file.height
      const width = Math.min(100, 64 * ratio)
      this.setData({
        path: file.path,
        warning: file.warning,
        frameStyle: 'width:' + width + '%;padding-top:' + width / ratio + '%',
      })
      this.select(target)
      wx.pageScrollTo({ scrollTop: 0 })
    })
  },
  targetChange(e: Input) {
    this.select(+e.detail.value)
  },
  select(target: number) {
    const view = selected(target)
    this.setData({
      target,
      values: percent(rows.find((b) => b.name === view?.name)?.rect || view?.rect || initial),
    })
    this.overlay()
  },
  nameChange(e: Input) {
    this.setData({ privateName: e.detail.value })
  },
  family() {
    this.setData({ phone: !this.data.phone })
  },
  adjust(e: WechatMiniprogram.CustomEvent<{ value: string }>) {
    const { i, step } = e.currentTarget.dataset
    const values = this.data.values.slice()
    values[i] = step ? String(Math.round((Number(values[i]) + Number(step)) * 10000) / 10000) : e.detail.value
    this.setData({ values })
    this.overlay()
  },
  overlay() {
    if (!photo) return
    const [x, y, w, h, r] = this.data.values.map(Number)
    const a = w * photo.width,
      b = h * photo.height
    const radius = Math.min(a, b) * r
    const style =
      'left:' +
      x +
      '%;top:' +
      y +
      '%;width:' +
      w +
      '%;height:' +
      h +
      '%;border-radius:' +
      radius / a +
      '% / ' +
      radius / b +
      '%'
    this.setData({ screenStyle: a > 0 && b > 0 && x >= 0 && y >= 0 && r >= 0 ? style : 'display:none' })
  },
  cancel() {
    photo = undefined
    this.setData({ path: '', privateName: '', phone: false })
  },
  save() {
    return this.run(async () => {
      if (!photo) return
      const { values, target, privateName, phone } = this.data
      const [x, y, w, h, radius] = values.map((v) => (v.trim() ? Number(v) / 100 : NaN))
      const name = selected(target)?.name || 'private-' + makeId()
      if (!target && rows.some((b) => b.isCustom && b.label === privateName.trim()))
        throw Error('已有同名私有机身，请更换名称')
      const item = singleBody(
        name,
        { x, y, w, h, radius },
        photo.png,
        privateName,
        phone ? 'phone' : 'camera',
      )
      if (
        rows.some((b) => b.name === name) &&
        !(await wx.showModal({ title: '替换已装视图？', content: item.label, confirmText: '替换' })).confirm
      )
        return
      await update([item])
      this.cancel()
      this.setData({ focus: name, brand: 1, query: '' })
      this.refresh()
      toast('机身已保存')
    })
  },
})
