import { Catalog } from '../core/catalog'
import { Photo, full } from '../core/types'
import { brands } from '../core/brands'
export const toast = (title: string) => wx.showToast({ title, icon: 'none' })
const key = 'pika.catalog.v1'
export const db = new Catalog({
  load: () => wx.getStorageSync(key),
  save: (s) => {
    try {
      wx.setStorageSync(key, s)
    } catch {
      toast('本地空间不足，修改尚未持久化')
      return false
    }
  },
})
export function basePhoto(): Photo {
  return {
    id: Date.now() + '-' + Math.random().toString(36).slice(2),
    name: '',
    time: Date.now(),
    path: '',
    width: 960,
    height: 640,
    meta: {},
    flag: 0,
    stars: 0,
    queue: false,
    tags: [],
    turn: 0,
    crop: { ...full },
    ratio: 0,
  }
}
if (!db.state.photos.length) {
  db.state.photos = ['暮色归航', '山间雾', '静水', '赤霞', '北境'].map((name, i) => ({
    ...basePhoto(),
    id: 'demo' + i,
    name: name + '.jpg',
    demo: true,
    path: '/samples/' + i + '.jpg',
    time: Date.UTC(2026, 9, i < 3 ? 18 : 17, 7 - i),
    height: i ? 1024 : 640,
    queue: i < 3,
    stars: [5, 4, 0, 3, 5][i],
    flag: i ? 0 : 1,
    meta: {
      make: brands[i],
      model: ['Leica M11', 'α7 IV', 'X-T5', 'EOS R5', 'Z 8'][i],
      lens: '35mm F2',
      focal: 35,
      aperture: 2,
      iso: 100,
      exposure: 1 / 500,
    },
  }))
  db.save()
}
export const queue = () => db.state.photos.filter((p) => p.queue)
export function theme() {
  return db.state.dark ? 'dark' : 'light'
}
export function inset() {
  const w = wx.getWindowInfo(),
    m = wx.getMenuButtonBoundingClientRect(),
    navTop = w.statusBarHeight || 20,
    navHeight = m.height ? m.height + 2 * Math.max(4, m.top - navTop) : 44,
    capsuleRight = m.left ? w.windowWidth - m.left + 8 : 104
  return {
    navTop,
    navHeight,
    capsuleRight,
    top: Math.max((m.bottom || 0) + 6, navTop + navHeight),
    bottom: w.safeArea ? Math.max(0, w.screenHeight - w.safeArea.bottom) : 0,
  }
}
export type Tap = WechatMiniprogram.TouchEvent
export type Input = WechatMiniprogram.CustomEvent<{ value: string }>
export const ds = (e: Tap) => e.currentTarget.dataset
export function open(page: string, id = '') {
  wx.navigateTo({ url: '/pages/' + page + '/' + page + '?id=' + encodeURIComponent(id) })
}
export function prompt(title: string, done: (v: string) => void, placeholderText = '') {
  wx.showModal({
    title,
    editable: true,
    placeholderText,
    success: (r) => {
      if (r.confirm && r.content?.trim()) done(r.content.trim())
    },
  })
}
