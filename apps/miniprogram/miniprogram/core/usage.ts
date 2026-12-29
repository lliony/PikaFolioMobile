export const USAGE_ORIGIN = 'https://pika.forbettter.site'
export const USAGE_PLATFORM = 'miniprogram'
export const USAGE_BUILD = '1.0.0'

export const USAGE_ROUTES = {
  register: '/v1/privacy/scopes',
  collect: '/v1/collect/desktop',
  revoke: '/v1/privacy/revocations',
  delete: '/v1/privacy/deletions',
} as const

export type UsageFeature =
  | 'view'
  | 'rate'
  | 'crop'
  | 'tone'
  | 'export'
  | 'collage'
  | 'transfer'

export const USAGE_FEATURES: readonly UsageFeature[] = [
  'view',
  'rate',
  'crop',
  'tone',
  'export',
  'collage',
  'transfer',
]

const FRAMES = new Set([
  'none',
  'brand',
  'solid',
  'polaroid',
  'floating',
  'film-scan',
  'film',
  'poster',
  'fuji-recipe',
  'travel',
  'torn',
  'popout',
  'journey',
  'camera-flip',
  'mixed',
])

const LAYOUTS = new Set([
  'auto',
  'grid',
  'masonry',
  'strip',
  'freeform',
  'magazine',
  'backdrop-strip',
  'cinema-blend',
  'center-focus',
])

const DAY_MS = 86_400_000
const BEIJING_OFFSET_MS = 8 * 3_600_000
const MAX_COUNTER = 1_000_000
const MAX_DEVICE_LEN = 64
const MAX_OS_VERSION_LEN = 32

export interface UsageStatus {
  available: boolean
  basic: boolean
  features: boolean
  canDelete: boolean
  revoking: boolean
  deleting: boolean
  pending: boolean
}

export interface UsageStorage {
  load(): string | undefined
  save(raw: string): boolean | void
}

export interface UsageHttpResponse {
  statusCode: number
  data: unknown
}

export interface UsageHttp {
  post(url: string, bearer: string, body: unknown): Promise<UsageHttpResponse>
}

export interface UsageJob {
  route: (typeof USAGE_ROUTES)[keyof typeof USAGE_ROUTES]
  bearer: string
  body: Record<string, unknown>
}

interface Keys {
  subject: string
  manage: string | null
  deletion: string
  deleting: boolean
}

interface UsageEvent {
  event_id: string
  ready: boolean
  at: string
  build: string
  platform: string
  device?: string
  os_version?: string
}

export interface UsageDeviceMeta {
  device?: string
  osVersion?: string
}

interface UsageSnapshot {
  day: string
  build: string
  platform: string
  rev: number
  sent: number
  counts: Record<UsageFeature, number>
  frame: Record<string, number>
  layout: Record<string, number>
}

interface Grant {
  epoch: number
  write: string
  registered: boolean
  events: UsageEvent[]
}

interface CurrentScope {
  keys: Keys
  first_day: string
  features: boolean
  grant: Grant
  prior: Grant | null
  snapshots: UsageSnapshot[]
  last_active: [string, string, string] | null
}

export interface PersistedUsageState {
  current: CurrentScope | null
  retired: Keys[]
}

export function beijingDay(ms: number): string {
  return new Date(ms + BEIJING_OFFSET_MS).toISOString().slice(0, 10)
}

export function shiftBeijingDay(ms: number, deltaDays: number): string {
  return new Date(ms + BEIJING_OFFSET_MS + deltaDays * DAY_MS).toISOString().slice(0, 10)
}

export function normalizeFrameCategory(category?: string): string {
  const raw = (category || 'unknown').trim().toLowerCase()
  if (FRAMES.has(raw)) return raw
  if (raw === 'film_scan' || raw === 'filmscan') return 'film-scan'
  if (raw === 'fuji_recipe' || raw === 'fujirecipe') return 'fuji-recipe'
  if (raw === 'camera_flip' || raw === 'cameraflip') return 'camera-flip'
  return 'unknown'
}

export function normalizeLayoutCategory(category?: string): string {
  const raw = (category || 'unknown').trim().toLowerCase()
  if (LAYOUTS.has(raw)) return raw
  if (raw === 'h' || raw === 'v' || raw === 'horizontal' || raw === 'vertical') return 'strip'
  if (raw === 'backdrop_strip' || raw === 'backdropstrip') return 'backdrop-strip'
  if (raw === 'cinema_blend' || raw === 'cinemablend') return 'cinema-blend'
  if (raw === 'center_focus' || raw === 'centerfocus') return 'center-focus'
  return 'unknown'
}

export function sanitizeUsageMeta(raw: string | undefined, maxLen: number): string | undefined {
  if (typeof raw !== 'string') return undefined
  const cleaned = raw
    .replace(/[\t\r\n]+/g, ' ')
    .replace(/[\x00-\x1f\x7f-\x9f]/g, '')
    .replace(/ {2,}/g, ' ')
    .trim()
  if (!cleaned) return undefined
  const truncated = cleaned.slice(0, maxLen).trimEnd()
  return truncated || undefined
}

function emptyCounts(): Record<UsageFeature, number> {
  return {
    view: 0,
    rate: 0,
    crop: 0,
    tone: 0,
    export: 0,
    collage: 0,
    transfer: 0,
  }
}

export function defaultRandomHex(byteLength: number): string {
  const out: string[] = []
  for (let i = 0; i < byteLength; i++) {
    out.push(Math.floor(Math.random() * 256).toString(16).padStart(2, '0'))
  }
  return out.join('')
}

export class UsageEngine {
  state: PersistedUsageState
  private readyRecorded = false
  private readonly randomHex: (bytes: number) => string
  private readonly platform: string
  private readonly build: string
  private readonly device?: string
  private readonly osVersion?: string

  constructor(
    initial?: PersistedUsageState,
    options?: {
      randomHex?: (bytes: number) => string
      platform?: string
      build?: string
      device?: string
      osVersion?: string
    },
  ) {
    this.state = initial
      ? {
          current: initial.current ?? null,
          retired: Array.isArray(initial.retired) ? initial.retired : [],
        }
      : { current: null, retired: [] }
    this.randomHex = options?.randomHex ?? defaultRandomHex
    this.platform = options?.platform ?? USAGE_PLATFORM
    this.build = options?.build ?? USAGE_BUILD
    this.device = sanitizeUsageMeta(options?.device, MAX_DEVICE_LEN)
    this.osVersion = sanitizeUsageMeta(options?.osVersion, MAX_OS_VERSION_LEN)
  }

  static fromJson(
    raw: string | undefined,
    options?: {
      randomHex?: (bytes: number) => string
      platform?: string
      build?: string
      device?: string
      osVersion?: string
    },
  ): UsageEngine {
    if (!raw) return new UsageEngine(undefined, options)
    try {
      const parsed = JSON.parse(raw) as PersistedUsageState
      if (parsed && typeof parsed === 'object') {
        return new UsageEngine(parsed, options)
      }
    } catch {}
    return new UsageEngine(undefined, options)
  }

  toJson(): string {
    return JSON.stringify(this.state)
  }

  private id(): string {
    return this.randomHex(16)
  }

  private secret(): string {
    return this.randomHex(32)
  }

  private makeGrant(epoch: number): Grant {
    return {
      epoch,
      write: this.secret(),
      registered: false,
      events: [],
    }
  }

  private ensureSnapshot(c: CurrentScope, day: string): UsageSnapshot {
    let snap = c.snapshots.find(
      (s) => s.day === day && s.platform === this.platform && s.build === this.build,
    )
    if (!snap) {
      snap = {
        day,
        build: this.build,
        platform: this.platform,
        rev: 1,
        sent: 0,
        counts: emptyCounts(),
        frame: {},
        layout: {},
      }
      c.snapshots.push(snap)
    }
    return snap
  }

  private recordActivity(c: CurrentScope, nowMs: number, ready: boolean): boolean {
    const day = beijingDay(nowMs)
    if (
      !ready &&
      c.last_active &&
      c.last_active[0] === day &&
      c.last_active[1] === this.build &&
      c.last_active[2] === this.platform
    ) {
      return false
    }
    c.last_active = [day, this.build, this.platform]
    if (day < c.first_day) c.first_day = day
    if (c.features) this.ensureSnapshot(c, day)
    c.grant.events.push({
      event_id: this.id(),
      ready,
      at: new Date(nowMs).toISOString(),
      build: this.build,
      platform: this.platform,
      ...(this.device ? { device: this.device } : {}),
      ...(this.osVersion ? { os_version: this.osVersion } : {}),
    })
    return true
  }

  status(available = true): UsageStatus {
    const deleting = this.state.retired.some((k) => k.deleting)
    const revoking = this.state.retired.some((k) => k.manage !== null)
    const c = this.state.current
    const pending =
      deleting ||
      revoking ||
      (c !== null &&
        (c.prior !== null ||
          !c.grant.registered ||
          c.grant.events.length > 0 ||
          c.snapshots.some((s) => s.rev > s.sent)))
    return {
      available,
      basic: c !== null,
      features: c !== null && c.features,
      canDelete: c !== null || this.state.retired.some((k) => !k.deleting),
      revoking,
      deleting,
      pending,
    }
  }

  ready(nowMs: number): boolean {
    if (this.readyRecorded) return false
    this.readyRecorded = true
    return this.state.current ? this.recordActivity(this.state.current, nowMs, true) : false
  }

  active(nowMs: number): boolean {
    return this.state.current ? this.recordActivity(this.state.current, nowMs, false) : false
  }

  configure(basic: boolean, features: boolean, nowMs: number): boolean {
    if (!basic) {
      if (this.state.current) {
        this.state.retired.push(this.state.current.keys)
        this.state.current = null
      }
      return this.state.retired.length > 0
    }
    const c = this.state.current
    if (c && c.features === features) return false
    if (!c) {
      this.state.current = {
        keys: {
          subject: this.id(),
          manage: this.secret(),
          deletion: this.secret(),
          deleting: false,
        },
        first_day: beijingDay(nowMs),
        features,
        grant: this.makeGrant(1),
        prior: null,
        snapshots: [],
        last_active: null,
      }
    } else {
      const next = this.makeGrant(c.grant.epoch + 1)
      const old = c.grant
      c.grant = next
      if (features) {
        c.prior = old.events.length > 0 ? old : null
      } else {
        if (c.prior) {
          c.grant.events.push(...c.prior.events)
          c.prior = null
        }
        c.grant.events.push(...old.events)
        c.snapshots = []
      }
      c.features = features
      c.last_active = null
    }
    // 运行中首次同意不补发 app_ready，只记本次前台活跃。
    this.readyRecorded = true
    return this.recordActivity(this.state.current!, nowMs, false)
  }

  requestDelete(): boolean {
    if (this.state.current) {
      this.state.retired.push(this.state.current.keys)
      this.state.current = null
    }
    for (const k of this.state.retired) {
      k.deleting = true
    }
    return this.state.retired.length > 0
  }

  mark(feature: UsageFeature, nowMs: number, category?: string): boolean {
    const c = this.state.current
    if (!c || !c.features) return false
    const snap = this.ensureSnapshot(c, beijingDay(nowMs))
    const currentCount = snap.counts[feature] ?? 0
    if (currentCount >= MAX_COUNTER) return false
    snap.counts[feature] = currentCount + 1
    snap.rev += 1
    if (feature === 'export') {
      const key = normalizeFrameCategory(category)
      snap.frame[key] = (snap.frame[key] ?? 0) + 1
    } else if (feature === 'collage') {
      const key = normalizeLayoutCategory(category)
      snap.layout[key] = (snap.layout[key] ?? 0) + 1
    }
    return true
  }

  prune(nowMs: number): boolean {
    const c = this.state.current
    if (!c) return false
    const cutoff = shiftBeijingDay(nowMs, -6)
    const before = c.snapshots.length + c.grant.events.length
    c.snapshots = c.snapshots.filter((s) => s.day >= cutoff)
    c.grant.events = c.grant.events.filter((e) => {
      const t = Date.parse(e.at)
      return Number.isFinite(t) && beijingDay(t) >= cutoff
    })
    let changed = c.snapshots.length + c.grant.events.length !== before
    if (c.prior) {
      const oldLen = c.prior.events.length
      c.prior.events = c.prior.events.filter((e) => {
        const t = Date.parse(e.at)
        return Number.isFinite(t) && beijingDay(t) >= cutoff
      })
      if (c.prior.events.length !== oldLen) changed = true
      if (c.prior.events.length === 0) c.prior = null
    }
    return changed
  }

  nextJob(): UsageJob | null {
    for (const k of this.state.retired) {
      if (k.manage) {
        return {
          route: USAGE_ROUTES.revoke,
          bearer: k.manage,
          body: {
            domain: 'desktop',
            subject: k.subject,
            deletion: k.deletion,
          },
        }
      }
      if (k.deleting) {
        return {
          route: USAGE_ROUTES.delete,
          bearer: k.deletion,
          body: {
            domain: 'desktop',
            subject: k.subject,
          },
        }
      }
    }
    const c = this.state.current
    if (!c) return null
    const g = c.prior ?? c.grant
    const features = c.features && c.prior === null
    const subject = c.keys.subject
    if (!g.registered) {
      if (!c.keys.manage) return null
      return {
        route: USAGE_ROUTES.register,
        bearer: c.keys.manage,
        body: {
          domain: 'desktop',
          subject,
          epoch: g.epoch,
          features,
          write: g.write,
          deletion: c.keys.deletion,
          version: 1,
        },
      }
    }
    const items: Record<string, unknown>[] = g.events.slice(0, 64).map((e) => ({
      kind: e.ready ? 'app_ready' : 'foreground_active',
      event_id: e.event_id,
      install_id: subject,
      first_day: c.first_day,
      occurred_at: e.at,
      platform: e.platform,
      build: e.build,
      ...(e.device ? { device: e.device } : {}),
      ...(e.os_version ? { os_version: e.os_version } : {}),
    }))
    if (features) {
      for (const s of c.snapshots) {
        if (items.length >= 64) break
        if (s.rev > s.sent) {
          items.push({
            kind: 'feature_day',
            install_id: subject,
            day: s.day,
            platform: s.platform,
            build: s.build,
            rule_version: 1,
            rev: s.rev,
            counts: { ...s.counts },
            frame: { ...s.frame },
            layout: { ...s.layout },
          })
        }
      }
    }
    if (items.length === 0) return null
    return {
      route: USAGE_ROUTES.collect,
      bearer: g.write,
      body: {
        schema_version: 1,
        items,
      },
    }
  }

  confirm(job: UsageJob, reply: unknown): boolean {
    const obj =
      reply && typeof reply === 'object' ? (reply as Record<string, unknown>) : null
    if (!obj) return false
    const ok = typeof obj.status === 'string' ? obj.status : undefined
    if (job.route === USAGE_ROUTES.revoke && ok === 'revoked') {
      const k = this.state.retired.find((item) => item.subject === job.body.subject)
      if (k) k.manage = null
      return true
    }
    if (job.route === USAGE_ROUTES.delete && ok === 'deleted') {
      this.state.retired = this.state.retired.filter((item) => item.subject !== job.body.subject)
      return true
    }
    const c = this.state.current
    if (!c) return false
    const g = c.prior ?? c.grant
    if (
      job.route === USAGE_ROUTES.register &&
      ok === 'accepted' &&
      obj.epoch === g.epoch &&
      job.body.write === g.write
    ) {
      g.registered = true
      return true
    }
    if (job.route !== USAGE_ROUTES.collect || g.write !== job.bearer) return false
    if (obj.error === 'invalid_credential') {
      g.registered = false
      return false
    }
    const results = Array.isArray(obj.results) ? obj.results : null
    const items = Array.isArray(job.body.items)
      ? (job.body.items as Record<string, unknown>[])
      : null
    if (!results || !items || results.length !== items.length) return false
    let complete = true
    for (let i = 0; i < items.length; i++) {
      const item = items[i]
      const res = results[i] as Record<string, unknown> | undefined
      const st = typeof res?.status === 'string' ? res.status : ''
      if (st !== 'accepted' && st !== 'duplicate' && st !== 'stale' && st !== 'rejected') {
        complete = false
        continue
      }
      if (item.kind === 'feature_day') {
        const snap = c.snapshots.find(
          (s) => s.day === item.day && s.build === item.build && s.platform === item.platform,
        )
        const rev = typeof item.rev === 'number' ? item.rev : 0
        if (snap && rev > snap.sent) snap.sent = rev
      } else {
        g.events = g.events.filter((e) => e.event_id !== item.event_id)
      }
    }
    if (c.prior && c.prior.events.length === 0) {
      c.prior = null
    }
    return complete
  }
}

export class UsageController {
  readonly engine: UsageEngine
  private readonly storage: UsageStorage
  private readonly http: UsageHttp
  private readonly origin: string
  private readonly clock: () => number
  private consentEpoch = 0
  private flushPromise: Promise<void> | null = null
  private delayMs = 5000
  private dueAt = 0
  private timer: ReturnType<typeof setTimeout> | undefined

  constructor(options: {
    storage: UsageStorage
    http: UsageHttp
    origin?: string
    clock?: () => number
    randomHex?: (bytes: number) => string
    device?: string
    osVersion?: string
  }) {
    this.storage = options.storage
    this.http = options.http
    this.origin = options.origin ?? USAGE_ORIGIN
    this.clock = options.clock ?? Date.now
    this.engine = UsageEngine.fromJson(this.storage.load(), {
      randomHex: options.randomHex,
      device: options.device,
      osVersion: options.osVersion,
    })
  }

  private save() {
    this.storage.save(this.engine.toJson())
  }

  status(): UsageStatus {
    return this.engine.status(true)
  }

  epoch(): number {
    return this.consentEpoch
  }

  ready(): UsageStatus {
    if (this.engine.ready(this.clock())) {
      this.save()
      this.wake()
    }
    return this.status()
  }

  active(): UsageStatus {
    if (this.engine.active(this.clock())) {
      this.save()
      this.wake()
    }
    return this.status()
  }

  configure(basic: boolean, features: boolean): UsageStatus {
    const prev = this.status()
    const changed = this.engine.configure(basic, features, this.clock())
    const next = this.status()
    if (prev.basic !== next.basic || prev.features !== next.features) {
      this.consentEpoch++
    }
    if (changed) {
      this.save()
      this.wake()
    }
    return next
  }

  requestDelete(): UsageStatus {
    const prev = this.status()
    const changed = this.engine.requestDelete()
    const next = this.status()
    if (prev.basic !== next.basic || prev.features !== next.features) {
      this.consentEpoch++
    }
    if (changed) {
      this.save()
      this.wake()
    }
    return next
  }

  mark(feature: UsageFeature, category?: string): UsageStatus {
    if (this.engine.mark(feature, this.clock(), category)) {
      this.save()
      this.schedule()
    }
    return this.status()
  }

  wake(): void {
    this.delayMs = 5000
    this.dueAt = 0
    if (this.timer !== undefined) {
      clearTimeout(this.timer)
      this.timer = undefined
    }
    void this.flush()
  }

  private schedule(): void {
    if (this.flushPromise || this.timer !== undefined) return
    const wait = Math.max(0, this.dueAt - this.clock())
    if (wait === 0) {
      void this.flush()
      return
    }
    this.timer = setTimeout(() => {
      this.timer = undefined
      void this.flush()
    }, wait)
  }

  async pumpOnce(): Promise<boolean> {
    if (this.engine.prune(this.clock())) this.save()
    const job = this.engine.nextJob()
    if (!job) return false
    let reply: unknown = null
    try {
      const res = await this.http.post(this.origin + job.route, job.bearer, job.body)
      if (res.statusCode === 401 && job.route === USAGE_ROUTES.collect) {
        reply = { error: 'invalid_credential' }
      } else if (res.statusCode >= 200 && res.statusCode < 300) {
        reply = res.data
      }
    } catch {
      reply = null
    }
    const ok = reply !== null && this.engine.confirm(job, reply)
    this.save()
    if (ok) {
      this.delayMs = 5000
      this.dueAt = 0
    } else {
      this.dueAt = this.clock() + this.delayMs
      this.delayMs = Math.min(this.delayMs * 2, 600_000)
    }
    return ok
  }

  flush(): Promise<void> {
    if (this.flushPromise) return this.flushPromise
    this.flushPromise = (async () => {
      try {
        while (true) {
          if (this.engine.prune(this.clock())) this.save()
          if (!this.engine.nextJob()) break
          if (this.clock() < this.dueAt) {
            this.schedule()
            break
          }
          const ok = await this.pumpOnce()
          if (!ok) {
            this.schedule()
            break
          }
        }
      } finally {
        this.flushPromise = null
      }
    })()
    return this.flushPromise
  }
}
