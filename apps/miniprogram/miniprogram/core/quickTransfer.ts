import { Delivery } from './types'
import { sha256 } from '../vendor/sha256'
export interface HttpAdapter {
  request(
    url: string,
    method: 'GET' | 'POST' | 'PUT',
    token: string,
    data?: unknown,
    binary?: boolean,
  ): Promise<unknown>
}
export interface FileItem {
  id: string
  name: string
  size: number
}
const block = 4 * 1024 * 1024
function check(valid: unknown): asserts valid {
  if (!valid) throw Error('请检查局域网地址、配对码或文件数据')
}
function key(v: unknown) {
  check(typeof v === 'string' && /^[\w-]{1,128}$/.test(v))
  return v
}
function safe(v: unknown) {
  check(
    typeof v === 'string' &&
      v.length > 0 &&
      encodeURIComponent(v).replace(/%../g, 'x').length <= 240 &&
      !/^\.|[\\/:\x00-\x1f]/.test(v),
  )
  return v
}
function file(f: FileItem) {
  check(Number.isSafeInteger(f.size) && f.size > 0 && f.size <= 128 * 1024 * 1024)
  return { name: safe(f.name), id: key(f.id), size: f.size }
}
export class QuickTransfer {
  private token = ''
  private base: string
  private secret: string
  constructor(
    private http: HttpAdapter,
    address: string,
  ) {
    const m = /^(?:http:\/\/)?((?:\d{1,3}\.){3}\d{1,3}):(\d{1,5})\/?(?:#([\w-]{1,128}))?$/.exec(
      address.trim(),
    )
    check(m && +m[2] > 0 && +m[2] <= 65535)
    const ip = m[1].split('.').map(Number),
      [a, b] = ip
    check(
      ip.join('.') === m[1] &&
        ip.every((x) => x <= 255) &&
        (a === 10 ||
          (a === 192 && b === 168) ||
          (a === 172 && b >= 16 && b <= 31) ||
          (a === 169 && b === 254) ||
          a === 127),
    )
    this.base = 'http://' + m[1] + ':' + m[2] + '/api/v1/'
    this.secret = m[3] || ''
  }
  private async call(path: string, data?: unknown, binary = false) {
    check(path === 'pair' || this.token)
    return this.http.request(
      this.base + path,
      data instanceof ArrayBuffer ? 'PUT' : data === undefined ? 'GET' : 'POST',
      this.token,
      data,
      binary,
    )
  }
  async pair(pin: string) {
    check(this.secret || /^\d{1,16}$/.test(pin))
    this.token = ''
    const r = (await this.call('pair', {
      name: 'PikaFolio Mobile',
      secret: this.secret,
      pin: this.secret ? '' : pin,
    })) as { code: string; token: string }
    const code = key(r.code)
    this.token = key(r.token)
    this.secret = ''
    return code
  }
  async status() {
    const r = (await this.call('status')) as Record<string, unknown>
    return { approved: r.approved === true, upload: r.upload === true, download: r.download === true }
  }
  async files() {
    const r = await this.call('shares/current')
    check(Array.isArray(r))
    return r.map(file)
  }
  async download(item: FileItem) {
    const f = file(item),
      data = await this.call('shares/current/files/' + f.id + '/original', undefined, true)
    check(data instanceof ArrayBuffer && data.byteLength === f.size)
    return data
  }
  async upload(name: string, mode: Delivery, prepare: (mode: Delivery) => Promise<ArrayBuffer>) {
    safe(name)
    const data = await prepare(mode),
      size = data.byteLength
    check(size > 0)
    if (mode !== 'original')
      name = name.replace(/\.[^.]+$/, '') + (mode === 'preview' ? '-2048.jpg' : '-PikaFolio.jpg')
    const plan = (await this.call('transfers', [{ name: safe(name), size, hash: sha256(data) }])) as {
      id: string
      files: { id: string; offset: number }[]
    }
    const path = 'transfers/' + key(plan.id),
      slot = plan.files[0],
      id = key(slot.id),
      offset = slot.offset
    check(
      Number.isSafeInteger(offset) &&
        offset >= 0 &&
        offset <= size &&
        (offset === size || offset % block === 0),
    )
    for (let i = offset; i < size; i += block)
      await this.call(path + '/files/' + id + '/chunks/' + i / block, data.slice(i, i + block))
    check((await this.call(path + '/complete', {})) === 1)
  }
}
export async function batch<T>(
  items: T[],
  action: (item: T) => Promise<void>,
  record: (item: T, ok: boolean) => void,
) {
  for (const item of items) {
    let ok = false
    try {
      await action(item)
      ok = true
    } catch {}
    record(item, ok)
  }
}
