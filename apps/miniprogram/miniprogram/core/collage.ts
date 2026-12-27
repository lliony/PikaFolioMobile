import { Layout, Rect } from './types'
export interface Layer extends Rect {
  angle: number
  z: number
}
export function swap<T>(list: T[], i: number, j: number) {
  const a = list.slice()
  ;[a[i], a[j]] = [a[j], a[i]]
  return a
}
export function rotateCell(l: Layer) {
  return { ...l, angle: (l.angle + 90) % 360 }
}
export function layout(
  kind: Layout,
  ratios: number[],
  horizontal = false,
  custom: Partial<Layer>[] = [],
) {
  const n = ratios.length,
    cells: Layer[] = []
  let width = 1000,
    height = 1000
  function add(x: number, y: number, w: number, h: number) {
    const gap = Math.min(9, w / 8, h / 8)
    cells.push({ x: x + gap, y: y + gap, w: w - gap * 2, h: h - gap * 2, angle: 0, z: cells.length })
  }
  const cols = Math.max(1, Math.ceil(Math.sqrt(n))),
    unit = 1000 / cols
  if (kind === 'strip' || kind === 'backdrop-strip') {
    let offset = 0
    for (const r of ratios) {
      const w = horizontal ? 1000 * r : 1000,
        h = horizontal ? 1000 : 1000 / r
      add(horizontal ? offset : 0, horizontal ? 0 : offset, w, h)
      offset += horizontal ? w : h
    }
    if (horizontal) width = offset || 1000
    else height = offset || 1000
    if (kind === 'backdrop-strip') {
      width += 280
      height += 280
      for (const c of cells) {
        c.x += 140
        c.y += 140
      }
    }
  } else if (kind === 'masonry') {
    const levels = Array(cols).fill(0)
    for (const r of ratios) {
      const j = levels.indexOf(Math.min(...levels))
      add(j * unit, levels[j], unit, unit / r)
      levels[j] += unit / r
    }
    height = Math.max(1, ...levels)
  } else if (kind === 'freeform') {
    ratios.forEach((r, i) => {
      const w = Math.min(650, 650 * r)
      add(500 - w / 2 + 120 * Math.sin(i * 4), 500 - w / r / 2 - 120 * Math.cos(i * 4), w, w / r)
      Object.assign(cells[i], { angle: i % 2 ? 8 : -6 }, custom[i])
    })
  } else if (kind === 'magazine' && n > 1) {
    add(0, 0, 635, 1000)
    for (let i = 1; i < n; i++) add(635, ((i - 1) * 1000) / (n - 1), 365, 1000 / (n - 1))
  } else if (kind === 'auto') {
    let y = 0
    for (let i = 0; i < n; i += cols) {
      const row = ratios.slice(i, i + cols),
        h = 1000 / row.reduce((a, b) => a + b, 0)
      let x = 0
      for (const r of row) {
        add(x, y, r * h, h)
        x += r * h
      }
      y += h
    }
    height = y || 1000
  } else {
    height = unit * Math.max(1, Math.ceil(n / cols))
    ratios.forEach((_, i) => add((i % cols) * unit, Math.floor(i / cols) * unit, unit, unit))
  }
  return { width, height, cells }
}
