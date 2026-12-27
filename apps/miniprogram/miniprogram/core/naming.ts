import { Photo, Frame } from './types'
export function day(time: number) {
  const d = new Date(time)
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, '0'),
    String(d.getDate()).padStart(2, '0'),
  ].join('-')
}
export function filename(template: string, p: Photo, frame: Frame, index: number, format: string) {
  const tokens: Record<string, string> = {
    name: p.name.replace(/\.[^.]*$/, ''),
    date: day(p.time),
    camera: p.meta.model || 'Camera',
    border: frame,
    index: String(index + 1).padStart(3, '0'),
  }
  const stem = template
    .replace(/\{(\w+)\}/g, (_, k: string) =>
      Object.prototype.hasOwnProperty.call(tokens, k) ? tokens[k] : '',
    )
    .replace(/[\\/:*?"<>|\x00-\x1f]/g, '_')
    .trim()
    .replace(/^\.+/, '')
  const suffix = template.endsWith('-{index}') ? '-' + tokens.index : ''
  const base = suffix ? stem.slice(0, -suffix.length) : stem
  return (base.slice(0, 64 - suffix.length) + suffix || 'PikaFolio') + (format ? '.' + format : '')
}
