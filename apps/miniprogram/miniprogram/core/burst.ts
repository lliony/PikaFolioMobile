import { Photo } from './types'
// 9 × 8 灰度缩略图，位串避免 JS 整数丢失精度。
export function dhash(gray: number[]) {
  if (gray.length !== 72) throw Error('需要 9×8 像素')
  return gray.map((v, i) => (i % 9 === 8 ? '' : v > gray[i + 1] ? '1' : '0')).join('')
}
export function distance(a: string, b: string) {
  return a.length === 64 && b.length === 64
    ? [...a].reduce((n, c, i) => n + Number(c !== b[i]), 0)
    : Infinity
}
export function bursts(photos: Photo[]) {
  const groups: Photo[][] = []
  for (const p of photos.slice().sort((a, b) => a.time - b.time)) {
    const g = groups[groups.length - 1],
      last = g?.[g.length - 1]
    if (last && p.time - last.time <= 2000 && distance(p.hash || '', last.hash || '') <= 8) g.push(p)
    else groups.push([p])
  }
  return groups
    .filter((g) => g.length >= 2)
    .map((g) => g.sort((a, b) => b.flag - a.flag || b.stars - a.stars))
}
