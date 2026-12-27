import { Photo, Style, defaults } from './types'
export interface StorageAdapter {
  load(): State | undefined
  save(state: State): void
}
export interface State {
  photos: Photo[]
  dark: boolean
  style: Style
  presets: { name: string; style: Style }[]
  sets: { name: string; ids: string[] }[]
  history: string[]
}
export class Catalog {
  state: State
  constructor(private adapter: StorageAdapter) {
    this.state = adapter.load() || {
      photos: [],
      dark: false,
      style: { ...defaults },
      presets: [],
      sets: [],
      history: [],
    }
  }
  save() {
    this.adapter.save(this.state)
  }
  update(ids: string[], patch: Partial<Photo>) {
    for (const p of this.state.photos) if (ids.includes(p.id)) Object.assign(p, patch)
    this.save()
  }
  tag(ids: string[], tag: string) {
    for (const p of this.state.photos) if (ids.includes(p.id) && !p.tags.includes(tag)) p.tags.push(tag)
    this.save()
  }
  collect(name: string, ids: string[]) {
    this.state.sets.push({ name, ids: [...ids] })
    this.save()
  }
  preset(name: string, style: Style) {
    this.state.presets.push({ name, style: { ...style } })
    this.save()
  }
  record(message: string) {
    this.state.history = [message, ...this.state.history].slice(0, 30)
    this.save()
  }
  list(query = '', filter = 0, sort = 0, set = -1) {
    const ids = this.state.sets[set]?.ids
    return this.state.photos
      .filter(
        (p) =>
          (!ids || ids.includes(p.id)) &&
          [
            true,
            p.flag === 1,
            p.stars >= 4,
            p.queue,
            /RAW\+JPG/i.test(p.name),
            !!p.meta.model,
            p.flag === -1,
          ][filter] &&
          [p.name, ...p.tags, p.meta.make, p.meta.model, p.meta.lens]
            .join(' ')
            .toLowerCase()
            .includes(query.trim().toLowerCase()),
      )
      .sort((a, b) =>
        sort === 1
          ? a.time - b.time
          : sort === 2
            ? b.stars - a.stars
            : sort === 3
              ? a.name.localeCompare(b.name)
              : b.time - a.time,
      )
  }
}
