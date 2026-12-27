import { Layer } from './collage'
import { filename } from './naming'
import { Photo, Style, Layout, layouts, defaults } from './types'
export interface StorageAdapter {
  load(): State | undefined
  save(state: State): void | boolean
}
export const studioDefaults = {
  mode: 0,
  kind: 'auto' as Layout,
  horizontal: false,
  stage: 0,
  format: 'jpg' as 'jpg' | 'png',
  limit: 2048,
  quality: 92,
  template: '{name}-{border}-{index}',
  keepExif: false,
}
export type Placement = Pick<Photo, 'turn' | 'crop' | 'ratio'>
export type Draft = typeof studioDefaults & {
  current: string
  slots: { id: string; layer: Partial<Layer>; placement?: Placement }[]
}
export interface State {
  draft?: Draft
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
    return this.adapter.save(this.state) !== false
  }
  update(ids: string[], patch: Partial<Photo>) {
    for (const p of this.state.photos) if (ids.includes(p.id)) Object.assign(p, patch)
    this.save()
  }
  rename(ordered: Photo[], template: string) {
    ordered.forEach((p, index) => {
      const dot = p.name.lastIndexOf('.')
      const ext = dot > 0 ? p.name.slice(dot + 1) : ''
      p.name = filename(template, p, (p.override || this.state.style).frame, index, ext)
    })
    return this.save()
  }
  studio(queue: Photo[]) {
    const d = this.state.draft
    const draft =
      d &&
      Array.isArray(d.slots) &&
      d.slots.every(
        (slot) =>
          typeof slot?.id === 'string' &&
          (!slot.placement ||
            (slot.placement.crop?.w > 0 &&
              slot.placement.crop?.h > 0 &&
              Number.isInteger(slot.placement.turn))),
      ) &&
      typeof d.horizontal === 'boolean' &&
      [0, 1, 2, 3].includes(d.stage) &&
      [0, 1].includes(d.mode) &&
      Object.prototype.hasOwnProperty.call(layouts, d.kind) &&
      ['jpg', 'png'].includes(d.format) &&
      [1280, 2048, 4096].includes(d.limit) &&
      Number.isFinite(d.quality) &&
      d.quality >= 40 &&
      d.quality <= 100 &&
      typeof d.template === 'string' &&
      typeof d.keepExif === 'boolean'
        ? d
        : undefined
    const { slots = [], current = '' } = draft || {}
    const options = { ...studioDefaults }
    if (draft) {
      for (const key of Object.keys(studioDefaults) as (keyof typeof studioDefaults)[])
        Object.assign(options, { [key]: draft[key] })
    }
    const remaining = new Map(queue.map((p) => [p.id, p]))
    const list: Photo[] = [],
      layers: Partial<Layer>[] = []
    const placements: Record<string, Placement> = {}
    for (const slot of slots) {
      const photo = remaining.get(slot.id)
      if (!photo) continue
      remaining.delete(slot.id)
      if (slot.placement) placements[slot.id] = slot.placement
      list.push(photo)
      layers.push({ ...slot.layer })
    }
    for (const photo of remaining.values()) {
      list.push(photo)
      layers.push({})
    }
    return {
      ...options,
      list,
      layers,
      placements,
      index: Math.max(
        0,
        list.findIndex((p) => p.id === current),
      ),
    }
  }
  resetDraft() {
    delete this.state.draft
    this.state.style = { ...defaults }
    for (const photo of this.state.photos) delete photo.override
    return this.save()
  }
  tag(ids: string[], tag: string) {
    for (const p of this.state.photos)
      if (ids.includes(p.id) && !p.tags.includes(tag)) p.tags.push(tag)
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
