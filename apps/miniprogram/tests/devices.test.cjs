const { test } = require('node:test')
const assert = require('node:assert/strict')
const { readFileSync } = require('node:fs')
const {
  registry,
  installable,
  matchDevice,
  resolveDevice,
  viewName,
} = require('../.build/core/deviceRegistry')
const {
  MiB,
  inspectPikabodies,
  exportPikabodies,
  inspectPNG,
  planUpdate,
  validateIndex,
  singleBody,
} = require('../.build/core/deviceBodies')
const { devicePlacement } = require('../.build/core/geometry')
const { render } = require('../.build/core/canvasRenderer')
const { defaults, full } = require('../.build/core/types')
const service = require('../.build/services/deviceBodies')
const png = readFileSync('miniprogram/devices/pikafolio-camera.png', 'base64')
const entry = ({ name, rect }) => ({ name, rect, png })
const [base, flip, color] = installable.map(entry)
const parse = (...items) => inspectPikabodies(JSON.stringify(items))
const stored = ({ png, ...body }, i) => ({ ...body, fileId: i + '.png' })
const rows = parse(base, flip, color).items.map(stored)
const custom = singleBody('private-abc', base.rect, png, '我的相机', 'camera')
test('冻结注册表、117 个视图和两张内置 PNG 逐字节一致', () => {
  const source = JSON.parse(readFileSync('../../assets/devices/cameras.json', 'utf8'))
  assert.deepEqual(registry, source)
  assert.equal(registry.length, 73)
  assert.equal(installable.length, 117)
  assert.equal(new Set(installable.map((v) => v.name)).size, 117)
  for (const d of source.slice(0, 2))
    assert.deepEqual(
      readFileSync('../../assets/devices/' + d.asset),
      readFileSync('miniprogram/devices/' + d.asset),
    )
  assert.equal(parse(...installable.map(entry)).items.length, 117)
})
test('EXIF 品牌、α、大小写、连字符和关键词匹配，配色优先于翻转和基础视图', () => {
  assert.equal(matchDevice(' SONY a-7 iV ').name, 'α7 IV')
  assert.equal(matchDevice('ILCE-7M4').name, 'α7 IV')
  const d = matchDevice('FujiFilm X100VI')
  assert.equal(viewName(d, 'black', true), color.name)
  assert.equal(viewName(d, 'other', true), flip.name)
  assert.equal(viewName(d), base.name)
  assert.equal(resolveDevice('iPhone 15 Pro', '', []).body.name, 'pikafolio-phone.png')
  assert.equal(resolveDevice('X-T5', '', []).body.name, 'pikafolio-camera.png')
  assert.equal(resolveDevice('X100VI', '', rows).body.name, base.name)
  assert.equal(resolveDevice('', custom.name, [custom]).body.label, '我的相机')
})
test('桌面包往返，私有机身过滤和替换摘要', () => {
  const { raw, count, skipped } = exportPikabodies([...rows, stored(custom, 5)], () => png)
  assert.equal(count, 3)
  assert.equal(skipped, 1)
  assert.deepEqual(JSON.parse(raw), [base, flip, color])
  assert.equal(inspectPikabodies(raw, rows).replaced, 3)
  assert.throws(() => parse(entry(custom)))
  assert.throws(() => singleBody('private-abc', base.rect, png, '   '))
})
test('整包拒绝重复、路径、未知字段、坏标定、损坏 PNG', () => {
  for (const bad of [
    base,
    { ...flip, name: '../bad.png' },
    { ...flip, extra: 1 },
    { ...flip, rect: { ...flip.rect, x: 1 } },
    { ...flip, rect: { ...flip.rect, radius: 0.51 } },
    { ...flip, png: png.slice(0, 100) + '!' + png.slice(101) },
    { ...flip, png: png.slice(0, 120) + 'ZZZZ' + png.slice(124) },
  ])
    assert.throws(() => parse(base, bad))
  assert.throws(() => validateIndex([{ ...rows[0], fileId: '../other.png' }]))
})
test('PNG 宽高和 18 MiB 限制，包体 32 MiB UTF-8 边界', () => {
  for (const n of [1, 2049]) {
    const image = Buffer.from(png, 'base64')
    image.writeUInt32BE(n, 16)
    assert.throws(() => inspectPNG(image.toString('base64')), /2048/)
  }
  assert.throws(() => inspectPNG('A'.repeat(24 * MiB + 4)), /18 MiB/)
  assert.throws(() => inspectPikabodies(' '.repeat(32 * MiB + 1)), /32 MiB/)
  assert.throws(() => inspectPikabodies(' '.repeat(32 * MiB - 1) + '中'), /32 MiB/)
})
test('20 MiB 按净库计算，先删附属后删基础', () => {
  const old = [{ ...rows[0], bytes: 18 * MiB }]
  const add = { ...rows[1], bytes: 2 * MiB }
  assert.equal(planUpdate(old, [add]).total, 20 * MiB)
  assert.throws(() => planUpdate(old, [{ ...add, bytes: add.bytes + 1 }]), /20 MiB/)
  assert.equal(planUpdate(old, [rows[0]]).total, rows[0].bytes)
  assert.throws(() => planUpdate(rows, [], base.name), /先删除/)
  const kept = planUpdate(planUpdate(rows, [], flip.name).keep, [], color.name).keep
  assert.deepEqual(planUpdate(kept, [], base.name).keep, [])
})
test('rotate270 双向横竖变换保留屏幕定位与圆角', () => {
  const rect = { x: 0.25, y: 0.125, w: 0.5, h: 0.75, radius: 0.1 }
  for (const [w, h] of [
    [400, 200],
    [200, 400],
  ]) {
    const stage = { x: 0, y: 0, w, h }
    const g = devicePlacement(stage, { width: h, height: w }, rect)
    assert.equal(g.rotate270, true)
    assert.deepEqual(g.screen, { x: 0.125 * w, y: 0.25 * h, w: 0.75 * w, h: 0.5 * h })
    assert.equal(g.radius, Math.min(0.75 * w, 0.5 * h) * 0.1)
    assert.equal(devicePlacement(stage, { width: w, height: h }, rect).rotate270, false)
  }
})
test('手机刘海压在照片上，相机照片在上层，兼容旧题字并保持 cover', () => {
  const image = { width: 200, height: 400 },
    photo = { width: 600, height: 400 }
  const scene = {
    photos: [{ ...photo, turn: 0, crop: full, meta: {}, time: 0 }],
    style: { ...defaults, device: '旧题字', frame: 'camera-flip', caption: -1 },
  }
  for (const family of ['camera', 'phone']) {
    const trace = []
    const ctx = new Proxy(
      {},
      {
        get:
          (_, k) =>
          (...args) =>
            trace.push([k, ...args]),
      },
    )
    render(ctx, scene, [photo], 1, undefined, undefined, { image, rect: base.rect, family })
    assert.deepEqual(
      trace.filter(([k]) => k === 'drawImage').map((t) => t[1]),
      family === 'phone' ? [photo, image] : [image, photo],
    )
    assert.ok(trace.some(([k, n]) => k === 'rotate' && n === -Math.PI / 2))
    assert.ok(trace.some(([k, s]) => k === 'fillText' && s === '旧题字'))
    assert.ok(trace.some(([k]) => k === 'arc'))
    const draw = trace.find(([k, i]) => k === 'drawImage' && i === photo)
    assert.equal(draw[4] / draw[5], 1.5)
  }
})
function fake() {
  const files = new Map()
  let index
  const fs = {
    readdirSync: (path) =>
      path === 'root'
        ? ['device-bodies']
        : [...files.keys()].filter((p) => p.startsWith(path + '/')).map((p) => p.slice(path.length + 1)),
    unlinkSync: (path) => files.delete(path),
    statSync: (path) => ({ size: files.get(path).length }),
    readFileSync: (path, encoding) => files.get(path).toString(encoding),
    writeFileSync: (path, data, encoding) => files.set(path, Buffer.from(data, encoding)),
  }
  global.wx = {
    env: { USER_DATA_PATH: 'root' },
    getFileSystemManager: () => fs,
    getStorageSync: (k) => (k.includes('device-bodies') ? index : undefined),
    setStorageSync(k, value) {
      if (k.includes('device-bodies')) index = structuredClone(value)
    },
    createOffscreenCanvas: () => ({
      createImage: () => ({
        set src(v) {
          this.onload()
        },
      }),
    }),
    showToast() {},
    showModal: async () => ({ confirm: true }),
    getWindowInfo: () => ({ windowWidth: 320, windowHeight: 568 }),
    getMenuButtonBoundingClientRect: () => ({ bottom: 56 }),
  }
  return { files, fs }
}
test('串行写入，第二张中断、解码失败和索引切换失败均保留旧库，重启清理孤儿', async () => {
  const { files, fs } = fake()
  await service.update(parse(base).items)
  const before = new Map(files),
    old = service.inventory()
  const write = fs.writeFileSync
  let writes = 0
  fs.writeFileSync = (...args) => {
    write(...args)
    if (++writes === 2) throw Error('中断')
  }
  await assert.rejects(service.update(parse(base, flip).items), /中断/)
  fs.writeFileSync = write
  assert.deepEqual(files, before)
  assert.deepEqual(service.inventory(), old)
  const decode = wx.createOffscreenCanvas
  wx.createOffscreenCanvas = () => ({
    createImage: () => ({
      set src(v) {
        this.onerror()
      },
    }),
  })
  await assert.rejects(service.update([custom]), /解码/)
  wx.createOffscreenCanvas = decode
  assert.deepEqual(files, before)
  const save = wx.setStorageSync
  wx.setStorageSync = () => {
    throw Error('写入失败')
  }
  await assert.rejects(service.update([custom]), /写入失败/)
  wx.setStorageSync = save
  files.set('root/device-bodies/orphan.png', Buffer.alloc(1))
  service.recover()
  assert.deepEqual(files, before)
  assert.deepEqual(service.inventory(), old)
  await Promise.all([service.update([custom]), service.update(parse(flip).items)])
  assert.equal(files.size, 3)
  assert.equal(service.inventory().length, 3)
  assert.equal(JSON.stringify(service.inventory()).includes(png), false)
  await service.update([], custom.name)
  assert.equal(files.size, 2)
})
test('聊天导入并转发备份，导出文件可重新解析且转发后清理', async () => {
  const { files } = fake()
  const path = 'in'
  files.set(path, Buffer.from(JSON.stringify([base])))
  wx.chooseMessageFile = async () => ({
    tempFiles: [{ path, size: files.get(path).length, name: 'demo.pikabodies' }],
  })
  const pack = await service.choosePackage()
  await service.update([...pack.items, custom])
  wx.canIUse = () => true
  let raw
  wx.shareFileMessage = async ({ filePath }) => {
    raw = files.get(filePath).toString()
  }
  await service.backup()
  assert.deepEqual(JSON.parse(raw), [base])
  assert.equal(files.size, 3)
})
test('三栏导航、缺件定位、单图标定保存、筛选、删除及缓存隔离', async () => {
  const { files } = fake()
  let page
  global.Page = (p) => {
    page = p
    p.setData = function (data, cb) {
      Object.assign(this.data, data)
      cb?.()
    }
  }
  global.Component = (c) => {
    page = c.methods
  }
  const xml = (path) => readFileSync('miniprogram/' + path + '.wxml', 'utf8')
  assert.doesNotMatch(xml('pages/gallery/gallery'), /settings/)
  assert.match(xml('pages/settings/settings'), /active="settings"/)
  assert.doesNotMatch(xml('pages/devices/devices'), /floating-tab-bar/)
  assert.deepEqual(
    [...xml('components/floating-tab-bar/index').matchAll(/data-page="(\w+)"/g)].map((m) => m[1]),
    ['gallery', 'color', 'export', 'settings'],
  )
  require('../.build/pages/devices/devices')
  page.onLoad({ id: flip.name })
  assert.equal(page.data.list[0].name, flip.name)
  files.set('temp', Buffer.from(png, 'base64'))
  wx.chooseMedia = async () => ({ tempFiles: [{ tempFilePath: 'temp', size: files.get('temp').length }] })
  wx.pageScrollTo = () => {}
  const event = (dataset) => ({ currentTarget: { dataset } })
  await page.choose(event({}))
  page.adjust(event({ i: 0, step: '0.1' }))
  await page.save()
  assert.equal(service.inventory()[0].name, flip.name)
  assert.ok(Math.abs(service.inventory()[0].rect.x - flip.rect.x - 0.001) < 1e-8)
  page.search({ detail: { value: 'Sony' } })
  assert.equal(page.data.list.length, 0)
  const devices = page
  require('../.build/pages/settings/settings')
  page.clean()
  assert.equal(files.size, 2)
  await devices.remove(event({ name: flip.name }))
  assert.equal(service.inventory().length, 0)
})
test('导出自动识别缺件，定向跳转后安装并返回，预览和输出复用同一位图', async () => {
  fake()
  let page, url
  global.Page = (p) => {
    page = p
    p.setData = function (data, cb) {
      Object.assign(this.data, data)
      cb?.()
    }
  }
  wx.navigateTo = (o) => {
    url = o.url
  }
  require('../.build/pages/export/export')
  page.preview = () => {}
  page.onShow()
  page.edit({ frame: 'camera-flip', deviceView: '' })
  const missing = page.data.missing
  assert.equal(missing, matchDevice(page.data.list[0].meta.model).asset)
  page.importBody()
  assert.equal(url, '/pages/devices/devices?id=' + missing)
  await service.update(parse(entry(installable.find((v) => v.name === missing))).items)
  page.onShow()
  assert.equal(page.data.missing, '')
  const { draw } = require('../.build/services/canvas')
  const loads = []
  const canvas = () => ({
    createImage: () => ({
      width: 900,
      height: 580,
      set src(path) {
        loads.push(path)
        this.onload()
      },
    }),
    getContext: () => new Proxy({}, { get: () => () => {} }),
  })
  await draw(canvas(), page.scene(), 800)
  await draw(canvas(), page.scene(), 2048)
  assert.equal(loads.filter((path) => path.includes('/device-bodies/')).length, 1)
  page.selectBody({ detail: { value: page.data.bodyNames.indexOf(color.name) } })
  assert.equal(page.data.missing, color.name)
})
test('无文件转发能力时保留可解析备份，用户确认后才复制路径', async () => {
  const { files } = fake()
  await service.update(parse(base).items)
  let copied
  wx.setClipboardData = async ({ data }) => {
    copied = data
  }
  await service.backup()
  assert.deepEqual(JSON.parse(files.get(copied).toString()), [base])
})
test('索引指向缺失文件时回退同系列内置机身，空桌面备份可解析', async () => {
  const { files } = fake()
  const phone = installable.find((v) => v.family === 'phone')
  await service.update(parse(entry(phone)).items)
  files.clear()
  const { missing, path } = service.deviceSource('', phone.name)
  assert.equal(missing, phone.name)
  assert.equal(path, '/devices/pikafolio-phone.png')
  assert.deepEqual(inspectPikabodies('[]').items, [])
})
