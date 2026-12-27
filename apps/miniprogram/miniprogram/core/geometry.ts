import { Photo, Rect, Style, crops, full } from './types'
export function rotate(p: Photo) {
  const { x, y, w, h } = p.crop
  return {
    ...p,
    turn: (p.turn + 1) % 4,
    crop: { x: Math.round((1 - y - h) * 1e12) / 1e12, y: x, w: h, h: w },
  }
}
export function crop(p: Photo, ratio: number) {
  if (!ratio) return { ...p, crop: { ...full }, ratio }
  const [a, b] = crops[ratio].split(':').map(Number),
    r = (a / b) * (p.turn % 2 ? p.width / p.height : p.height / p.width)
  const w = Math.min(1, r),
    h = Math.min(1, 1 / r)
  return { ...p, ratio, crop: { x: (1 - w) / 2, y: (1 - h) / 2, w, h } }
}
export const aspect = (p: Photo) =>
  ((p.turn % 2 ? p.height / p.width : p.width / p.height) * p.crop.w) / p.crop.h
export function geometry(r: number, s: Style) {
  const f = s.frame,
    pad =
      f === 'none'
        ? 0
        : Math.max(
            s.margin * 10,
            (
              {
                film: 65,
                'film-scan': 50,
                'camera-flip': 90,
                journey: 110,
                popout: 70,
                torn: 28,
                floating: 90,
              } as Partial<Record<typeof f, number>>
            )[f] || 0,
          )
  const borderMark = (s.mark >= 0 || !!s.png) && s.position >= 12
  const footer =
    (borderMark ? 76 : 0) +
    Math.max(
      s.caption >= 0 ? 115 : 0,
      (
        { brand: 135, polaroid: 205, poster: 190, travel: 160, 'fuji-recipe': 165 } as Partial<
          Record<typeof f, number>
        >
      )[f] || 0,
    )
  const w = 1000 - 2 * pad,
    h = w / (f === 'film-scan' ? (s.scan === '135' ? 1.5 : 1) : r)
  const photo: Rect = { x: pad, y: pad, w, h }
  return { photo, height: h + 2 * pad + footer, footer, pad }
}
