import { ColorAdjust, defaultColor } from './lut'
export { ColorAdjust, defaultColor }
export const frames = {
  brand: '品牌画框',
  polaroid: '拍立得',
  film: '胶片',
  poster: '海报',
  solid: '纯色',
  none: '无边框',
  floating: '悬浮模糊',
  torn: '撕拉相纸',
  'film-scan': '胶片扫描',
  travel: '旅行',
  journey: '旅途窗景',
  'camera-flip': '设备取景',
  'fuji-recipe': '富士配方',
  popout: '破框画框',
}
export const layouts = {
  auto: '自适应',
  grid: '网格',
  masonry: '瀑布流',
  strip: '长图',
  freeform: '自由画板',
  magazine: '杂志',
  'backdrop-strip': '背景浮框',
}
export type Frame = keyof typeof frames
export type Layout = keyof typeof layouts
export const crops = ['原图', '1:1', '4:5', '3:2', '16:9', '2.35:1'] as const
export const captions = ['经典', '分栏', '居中', '极简'] as const
export const marks = ['文字', '胶片日期', '胶囊', '印章', '日历'] as const
export const positions = [
  '左上',
  '中上',
  '右上',
  '左中',
  '中心',
  '右中',
  '左下',
  '中下',
  '右下',
  '框左上',
  '框中上',
  '框右上',
  '框左下',
  '框中下',
  '框右下',
] as const
export type Delivery = 'original' | 'rendered' | 'preview'
export interface Rect {
  x: number
  y: number
  w: number
  h: number
}
export interface Meta {
  make?: string
  software?: string
  model?: string
  lens?: string
  focal?: number
  aperture?: number
  exposure?: number
  iso?: number
  date?: string
  orientation?: number
}
export interface Photo {
  id: string
  name: string
  path: string
  width: number
  height: number
  time: number
  meta: Meta
  hash?: string
  flag: number
  stars: number
  queue: boolean
  tags: string[]
  turn: number
  crop: Rect
  ratio: number
  demo?: boolean
  override?: Style
}
export interface Style {
  frame: Frame
  margin: number
  paper: string
  caption: number
  title: string
  detail: string
  brand: string
  mark: number
  position: number
  water: string
  png: string
  opacity: number
  recipe: string
  scan: string
  zoom: number
  device: string
  deviceView?: string
  color?: ColorAdjust
}
export const defaults: Style = {
  frame: 'brand',
  margin: 5,
  paper: '#ffffff',
  caption: 0,
  title: '',
  detail: '',
  brand: '',
  mark: -1,
  position: 8,
  water: 'PikaFolio',
  png: '',
  opacity: 85,
  recipe: 'Classic Chrome',
  scan: '135',
  zoom: 1,
  device: 'Pika X',
  deviceView: '',
  color: { ...defaultColor },
}
export const full = { x: 0, y: 0, w: 1, h: 1 }
export const labels = (obj: Record<string, string>) =>
  Object.keys(obj).map((key) => ({ key, name: obj[key] }))
export function params(m: Meta) {
  const t = m.exposure
  return [
    m.focal && m.focal + 'mm',
    m.aperture && 'ƒ/' + m.aperture,
    t && (t < 1 ? '1/' + Math.round(1 / t) : t) + 's',
    m.iso && 'ISO ' + m.iso,
  ]
    .filter(Boolean)
    .join('  ')
}
