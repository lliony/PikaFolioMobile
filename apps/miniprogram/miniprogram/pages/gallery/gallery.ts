import { db, queue, theme, inset, Tap, ds, Input, open, prompt, toast } from '../../services/store'
import { importAlbum } from '../../services/media'
import { day } from '../../core/naming'
import { bursts } from '../../core/burst'
import { Photo } from '../../core/types'
import { usageMark } from '../../services/usage'
type Tile = Photo & { selected: boolean; stack: number; format: string }
let dragAnchor = ''
let dragBase: string[] = []
let dragAdding = true
let dragRects: { id: string; left: number; right: number; top: number; bottom: number }[] = []

Page({
  data: {
    ...inset(),
    theme: theme(),
    count: 0,
    total: 0,
    query: '',
    filter: 0,
    sort: 0,
    set: 0,
    sets: ['全部集合'],
    multi: false,
    allSelected: false,
    ids: [] as string[],
    stack: true,
    groups: [] as { date: string; day: string; month: string; key: string; items: Tile[] }[],
    filters: ['全部', '留旗', '四星+', '待导出', 'RAW+JPG', '器材', '弃旗'],
    sorts: ['最新', '最早', '星级', '文件名'],
  },
  onShow() {
    this.refresh()
  },
  refresh() {
    const { query, filter, sort, set, ids, stack } = this.data
    const list = db.list(query, filter, sort, set - 1),
      groups = this.data.groups.slice(0, 0),
      counts = new Map<string, number>()
    if (stack) for (const g of bursts(list)) g.forEach((p, i) => counts.set(p.id, i ? 0 : g.length))
    for (const p of list) {
      if (counts.get(p.id) === 0) continue
      const date = day(p.time),
        tile = {
          ...p,
          format: /RAW\+JPG/i.test(p.name)
            ? 'RAW+JPG'
            : p.name.split('.').pop()!.toUpperCase().slice(0, 6),
          selected: ids.includes(p.id),
          stack: counts.get(p.id) || 1,
        }
      let group = groups[groups.length - 1]
      if (!group || group.date !== date) {
        group = {
          date,
          day: date.slice(8),
          month: date.slice(0, 7).replace('-', ' / '),
          key: p.id,
          items: [],
        }
        groups.push(group)
      }
      group.items.push(tile)
    }
    const visibleIds = groups.reduce((acc, g) => acc.concat(g.items.map((item) => item.id)), [] as string[])
    this.setData({
      groups,
      total: list.length,
      allSelected: visibleIds.length > 0 && visibleIds.every((id) => ids.includes(id)),
      count: queue().length,
      theme: theme(),
      sets: ['全部集合', ...db.state.sets.map((s) => s.name)],
    })
  },
  clearSearch() {
    this.setData({ query: '' })
    this.refresh()
  },
  change(e: Input) {
    const k = e.currentTarget.dataset.key
    this.setData({ [k]: k === 'query' ? e.detail.value : +e.detail.value })
    this.refresh()
  },
  filter(e: Tap) {
    this.setData({ filter: +ds(e).i })
    this.refresh()
  },
  stack() {
    this.setData({ stack: !this.data.stack })
    this.refresh()
  },
  multi() {
    this.setData({ multi: !this.data.multi, ids: [], allSelected: false })
    this.refresh()
  },
  selectAll() {
    const visibleIds = this.data.groups.reduce((acc, g) => acc.concat(g.items.map((item) => item.id)), [] as string[])
    this.setData({ ids: this.data.allSelected ? [] : visibleIds })
    this.refresh()
  },
  tap(e: Tap) {
    const id = ds(e).id,
      { ids, multi } = this.data
    if (!multi) return open('viewer', id)
    this.setData({ ids: ids.includes(id) ? ids.filter((v) => v !== id) : [...ids, id] })
    this.refresh()
  },
  longpress(e: Tap) {
    const id = ds(e).id,
      { ids } = this.data
    dragAnchor = id
    dragBase = [...ids]
    dragAdding = !ids.includes(id)
    const next = dragAdding ? [...ids, id] : ids.filter((v) => v !== id)
    this.setData({ multi: true, ids: next })
    this.refresh()
    wx.createSelectorQuery()
      .selectAll('.tile')
      .fields({ dataset: true, rect: true })
      .exec((res) => {
        const nodes = (res?.[0] || []) as {
          dataset?: { id?: string }
          left: number
          right: number
          top: number
          bottom: number
        }[]
        dragRects = nodes
          .filter((n) => !!n.dataset?.id)
          .map((n) => ({
            id: String(n.dataset!.id),
            left: n.left,
            right: n.right,
            top: n.top,
            bottom: n.bottom,
          }))
      })
  },
  dragSelectMove(e: WechatMiniprogram.TouchEvent) {
    if (!dragAnchor || !this.data.multi || !dragRects.length || !e.touches?.length) return
    const { clientX: x, clientY: y } = e.touches[0]
    const hit = dragRects.find((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)
    if (!hit) return
    const ordered = this.data.groups.reduce(
      (acc, g) => acc.concat(g.items.map((item) => item.id)),
      [] as string[],
    )
    const a = ordered.indexOf(dragAnchor)
    const b = ordered.indexOf(hit.id)
    if (a < 0 || b < 0) return
    const range = ordered.slice(Math.min(a, b), Math.max(a, b) + 1)
    const base = new Set(dragBase)
    for (const rid of range) {
      if (dragAdding) base.add(rid)
      else base.delete(rid)
    }
    const next = Array.from(base)
    if (next.length !== this.data.ids.length || next.some((v, i) => v !== this.data.ids[i])) {
      this.setData({ ids: next })
      this.refresh()
    }
  },
  dragSelectEnd() {
    dragAnchor = ''
    dragRects = []
  },
  act(e: Tap) {
    const ids = this.data.ids,
      k = ds(e).k
    if (!ids.length) return toast('请先选片')
    if (k === 'rename') {
      const { query, filter, sort, set } = this.data
      const selected = new Set(ids)
      const ordered = db.list(query, filter, sort, set - 1).filter((p) => selected.has(p.id))
      if (!ordered.length) return toast('当前筛选中没有已选照片')
      return prompt(
        '重命名 ' + ordered.length + ' 张 · 仅改图库名称',
        (template) => {
          const saved = db.rename(ordered, template)
          this.multi()
          if (saved) toast('已重命名 ' + ordered.length + ' 张')
        },
        '{date}-{index} 或 {name}-{index}',
      )
    }
    if (k === 'tag' || k === 'set')
      return prompt(k === 'tag' ? '输入标签' : '新建虚拟集合', (name) => {
        if (k === 'tag') db.tag(ids, name)
        else db.collect(name, ids)
        this.multi()
      })
    const changedKeep =
      k === 'keep' && db.state.photos.some((p) => ids.includes(p.id) && p.flag !== 1)
    db.update(ids, k === 'keep' ? { flag: 1 } : { queue: k === 'add' })
    if (changedKeep) usageMark('rate')
    this.multi()
    toast(k === 'add' ? '已加入 ' + ids.length + ' 张到导出队列' : k === 'remove' ? '已移出 ' + ids.length + ' 张' : '已留旗 ' + ids.length + ' 张')
  },
  go(e: Tap) {
    open(ds(e).page)
  },
  async album() {
    const before = db.state.photos.length
    await importAlbum()
    const added = Math.max(0, db.state.photos.length - before)
    this.setData({ filter: 0, set: 0, query: '' })
    this.refresh()
    if (added > 0) toast('已导入 ' + added + ' 张照片')
  },
})
