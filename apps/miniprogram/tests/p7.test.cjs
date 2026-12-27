const { test } = require('node:test')
const assert = require('node:assert/strict')
const { readFileSync } = require('node:fs')
const { writeExif } = require('../.build/core/exifWriter')
const { exif } = require('../.build/core/exif')
const { Catalog } = require('../.build/core/catalog')
const jpeg = Uint8Array.from(readFileSync('miniprogram/samples/0.jpg')).buffer
const meta = {
  make: 'SONY',
  model: 'α7 IV',
  lens: '镜头 50mm',
  date: '2026:12:27 17:21:03',
  focal: 50.5,
  aperture: 2.8,
  exposure: 1 / 320,
  iso: 640,
  orientation: 6,
}
const expected = { ...meta, orientation: 1, software: 'PikaFolio MiniProgram' }
test('示例 JPEG 写回全部字段，双时间标签和方向转正', () => {
  const result = writeExif(jpeg, meta)
  assert.deepEqual(exif(result), expected)
  assert.equal(Buffer.from(result).toString('latin1').split(meta.date).length, 3)
  assert.deepEqual(exif(writeExif(jpeg, { model: 'Z 8', exposure: 1 / 8000 })), {
    model: 'Z 8',
    exposure: 1 / 8000,
    orientation: 1,
    software: expected.software,
  })
})
test('替换多个旧 APP1，保留 JFIF、其他段及扫描数据，反复写回不增长', () => {
  const head = [255, 216, 255, 224, 0, 4, 1, 2],
    tail = [255, 218, 0, 2, 255, 0, 225, 255, 217]
  const segment = [255, 225, 0, 4, 77, 66],
    other = [255, 226, 0, 3, 8]
  const source = Uint8Array.of(...head, ...segment, ...other, ...segment, ...tail).buffer
  const result = writeExif(source, meta)
  assert.deepEqual(result, writeExif(Uint8Array.of(...head, ...other, ...tail).buffer, meta))
  assert.deepEqual(writeExif(result, meta), result)
  assert.deepEqual([...new Uint8Array(result).slice(-tail.length)], tail)
})
test('PNG、空缓冲、截断段和异常长度透传', () => {
  for (const bytes of [
    [],
    [137, 80, 78, 71],
    [255, 216],
    [255, 216, 255, 225, 0, 1],
    [255, 216, 255, 225, 255, 255],
    [255, 216, 255, 218, 0, 8],
  ]) {
    const buf = Uint8Array.from(bytes).buffer
    assert.equal(writeExif(buf, meta), buf)
  }
  assert.equal(writeExif(null, meta), null)
})
let snapshot, page
const messages = [],
  files = new Map([['canvas', jpeg]])
const fs = {
  accessSync() {},
  readFileSync: (path) => files.get(path),
  writeFileSync: (path, data) => files.set(path, data),
  unlinkSync: (path) => files.delete(path),
  copyFileSync: (from, to) => files.set(to, files.get(from)),
}
global.wx = {
  env: { USER_DATA_PATH: 'data' },
  getFileSystemManager: () => fs,
  getStorageSync: () => snapshot,
  setStorageSync: (_, s) => {
    snapshot = JSON.parse(JSON.stringify(s))
  },
  getWindowInfo: () => ({ windowWidth: 320, windowHeight: 568, pixelRatio: 2 }),
  getMenuButtonBoundingClientRect: () => ({ bottom: 56 }),
  showToast: ({ title }) => messages.push(title),
}
const media = require('../.build/services/media')
const canvas = require('../.build/services/canvas')
canvas.node = async () => ({})
canvas.draw = async () => {}
const { db } = require('../.build/services/store')
const initial = structuredClone(snapshot)
function open(name) {
  db.state = structuredClone(initial)
  global.Page = (p) => {
    page = p
    p.setData = (data, cb) => {
      Object.assign(p.data, data)
      cb?.()
    }
  }
  const path = require.resolve('../.build/pages/' + name + '/' + name)
  delete require.cache[path]
  require(path)
  page.onShow?.()
  return page
}
const tap = (k, i) => ({ currentTarget: { dataset: { k, i } } })
const touch = (...xy) => ({ touches: xy.map(([clientX, clientY]) => ({ clientX, clientY })) })
const end = (x, y) => ({ touches: [], changedTouches: [{ clientX: x, clientY: y }] })
test('原生分享成功、取消静默与失败反馈', async () => {
  wx.showShareImageMenu = ({ path, success }) => success(path)
  assert.equal(await media.shareImage('canvas'), true)
  wx.showShareImageMenu = ({ fail }) => fail({ errMsg: 'showShareImageMenu:fail cancel' })
  assert.equal(await media.shareImage('canvas'), false)
  assert.deepEqual(messages, [])
  wx.showShareImageMenu = ({ fail }) => fail({ errMsg: 'fail' })
  assert.equal(await media.shareImage('canvas'), false)
  assert.match(messages.pop(), /失败/)
})
test('能力检测失败或缺少接口时预览并提示长按转发', async () => {
  const calls = []
  wx.previewImage = ({ urls, success }) => {
    calls.push(urls)
    success()
  }
  wx.canIUse = () => false
  assert.equal(await media.shareImage('photo'), true)
  delete wx.showShareImageMenu
  delete wx.canIUse
  assert.equal(await media.shareImage('photo'), true)
  assert.deepEqual(calls, [['photo'], ['photo']])
  assert.match(messages.pop(), /长按/)
})
test('EXIF 写入失败保留 Canvas 原文件，PNG 及关闭开关不注入', async () => {
  const saved = []
  wx.saveImageToPhotosAlbum = async ({ filePath }) => saved.push([filePath, files.get(filePath)])
  const write = fs.writeFileSync
  fs.writeFileSync = (path) => {
    files.set(path, null)
    throw Error('full')
  }
  await media.save('canvas', 'out.jpg', meta)
  fs.writeFileSync = write
  await media.save('canvas', 'out.png', meta)
  await media.save('canvas', 'out.jpg')
  assert.deepEqual(saved, [
    ['canvas', jpeg],
    ['data/exports/out.png', jpeg],
    ['data/exports/out.jpg', jpeg],
  ])
  assert.equal(files.size, 1)
})
test('开启保留时相册及完成区分享均可读回首图 EXIF，关闭清理临时图', async () => {
  const p = open('export')
  db.state.photos[0].meta = meta
  p.pick(tap('mode', 1))
  p.pick(tap('keepExif', true))
  media.permission = async () => true
  canvas.output = async () => 'canvas'
  const seen = []
  wx.saveImageToPhotosAlbum = async ({ filePath }) => seen.push(exif(files.get(filePath)))
  wx.showShareImageMenu = ({ path, success }) => {
    seen.push(exif(files.get(path)))
    success()
  }
  p.show()
  await p.run(tap('start'))
  assert.deepEqual(p.data.saved, [0])
  await p.share(tap('', 0))
  assert.deepEqual(seen, [expected, expected])
  p.close()
  assert.equal(files.size, 1)
})
test('筛选及排序优先于勾选顺序，逻辑改名保留扩展名、路径与未命中项', () => {
  const p = open('gallery')
  const photos = db.state.photos
  photos[0].name = 'A.one.JPG'
  photos[4].name = 'B.png'
  p.setData({ multi: true, ids: ['demo0', 'demo2', 'demo4'], filter: 2, sort: 1 })
  wx.showModal = ({ success }) => success({ confirm: true, content: '{name}-{index}' })
  p.act(tap('rename'))
  assert.equal(snapshot.photos[4].name, 'B-001.png')
  assert.equal(snapshot.photos[0].name, 'A.one-002.JPG')
  assert.deepEqual(snapshot.photos[2], initial.photos[2])
  assert.equal(snapshot.photos[0].path, initial.photos[0].path)
  db.rename([photos[0]], '{date}-{index}')
  assert.match(snapshot.photos[0].name, /^\d{4}-\d\d-\d\d-001\.JPG$/)
})
test('Storage 冷启动恢复样式、覆写、顺序、旋转、图层与输出，增删队列按 ID 对齐', () => {
  const p = open('export')
  p.edit({ frame: 'journey', zoom: 2.2, water: 'sample' })
  p.scope()
  p.edit({ title: 'override' })
  p.pick(tap('mode', 1))
  p.pick(tap('kind', 'freeform'))
  p.move()
  p.pick(tap('index', 2))
  p.transform(tap('rotate'))
  p.layer(tap('angle'))
  p.pick(tap('quality', 77))
  p.pick(tap('template', '{index}'))
  p.pick(tap('keepExif', true))
  const fresh = new Catalog({ load: () => structuredClone(snapshot) })
  const restored = fresh.studio(fresh.state.photos.filter((photo) => photo.queue))
  assert.deepEqual(
    restored.list.map((p) => p.id),
    ['demo2', 'demo1', 'demo0'],
  )
  assert.equal(restored.placements.demo2.turn, 1)
  assert.equal(restored.list[0].turn, 0)
  assert.equal(restored.layers[0].angle, 84)
  assert.equal(restored.list[2].override.title, 'override')
  assert.equal(fresh.state.style.zoom, 2.2)
  assert.equal(restored.mode, 1)
  assert.equal(restored.kind, 'freeform')
  assert.equal(restored.quality, 77)
  assert.equal(restored.template, '{index}')
  assert.ok(restored.keepExif)
  const changed = fresh.studio([fresh.state.photos[0], fresh.state.photos[3]])
  assert.deepEqual(changed.layers, [{}, {}])
  assert.deepEqual(changed.placements, {})
  wx.showModal = ({ success }) => success({ confirm: true })
  p.resetDraft()
  assert.equal(snapshot.draft, undefined)
  assert.deepEqual(snapshot.photos, initial.photos)
  assert.deepEqual(snapshot.style, initial.style)
})
test('自由画板拖动、滑杆、单层及整图重置', () => {
  const p = open('export')
  p.pick(tap('mode', 1))
  p.pick(tap('kind', 'freeform'))
  p.dragStart({ touches: [{ x: 0, y: 10 }] })
  p.dragMove({ touches: [{ x: 500, y: -200 }] })
  p.dragEnd()
  assert.deepEqual(snapshot.draft.slots[0].layer, { x: 900, y: 0 })
  assert.equal(p.data.x, 900)
  p.slide({ ...tap('y'), type: 'change', detail: { value: 236 } })
  assert.equal(snapshot.draft.slots[0].layer.y, 236)
  p.resetLayer()
  assert.deepEqual(snapshot.draft.slots[0].layer, {})
  p.resetCollage()
  assert.equal(snapshot.draft.kind, 'auto')
})
test('暗房滑动切换、捏合限幅、放大平移、双击复位和长按互斥', async () => {
  const p = open('viewer')
  p.onLoad({ id: 'demo0' })
  p.data.showInfo = false
  p.start(touch([200, 100]))
  p.release(end(50, 95))
  p.tap()
  assert.equal(p.data.index, 1)
  p.start(touch([0, 0], [10, 0]))
  p.motion(touch([0, 0], [100, 0]))
  assert.equal(p.data.zoom, 4)
  p.release(end(0, 0))
  p.start(touch([50, 100]))
  p.motion(touch([150, 100]))
  p.release(end(150, 100))
  assert.ok(p.data.panX > 0)
  assert.equal(p.data.index, 1)
  for (let i = 0; i < 2; i++) {
    p.start(touch([50, 50]))
    p.release(end(50, 50))
    p.tap()
  }
  assert.equal(p.data.zoom, 1)
  assert.equal(p.data.panX, 0)
  p.start(touch([20, 20]))
  p.hold()
  assert.equal(p.data.original, true)
  p.release(end(20, 20))
  p.tap()
  await new Promise((resolve) => setTimeout(resolve, 300))
  assert.equal(p.data.hide, false)
  assert.equal(p.data.original, false)
})
test('捏合回到 1 倍后松开剩余手指不翻页，单击仍可进入沉浸态', async () => {
  const p = open('viewer')
  p.onLoad({ id: 'demo1' })
  p.start(touch([0, 0], [100, 0]))
  p.motion(touch([0, 0], [10, 0]))
  assert.equal(p.data.zoom, 1)
  p.release(touch([10, 0]))
  p.release(end(100, 0))
  assert.equal(p.data.index, 1)
  p.start(touch([100, 0]))
  p.release(end(100, 0))
  p.tap()
  await new Promise((resolve) => setTimeout(resolve, 300))
  assert.equal(p.data.hide, true)
  p.onUnload()
})
test('超长文件名仍保留编号，无扩展名不追加点，存储失败不误报成功', () => {
  const p = open('gallery')
  db.state.photos[0].name = 'a'.repeat(90) + '.JPG'
  db.state.photos[1].name = 'photo'
  p.setData({ multi: true, ids: ['demo0', 'demo1'] })
  const save = wx.setStorageSync
  wx.setStorageSync = () => {
    throw Error('quota')
  }
  wx.showModal = ({ success }) => success({ confirm: true, content: '{name}-{index}' })
  p.act(tap('rename'))
  wx.setStorageSync = save
  assert.match(db.state.photos[0].name, /-001\.JPG$/)
  assert.equal(db.state.photos[1].name, 'photo-002')
  assert.match(messages.pop(), /空间不足/)
})
test('图库持久化失败时撤销导入并清理副本', async () => {
  const before = db.state.photos.slice()
  const paths = [...files.keys()]
  const save = wx.setStorageSync
  wx.setStorageSync = () => {
    throw Error('full')
  }
  wx.getImageInfo = async () => ({ width: 960, height: 640 })
  try {
    await assert.rejects(media.importPhoto(jpeg), /图库保存失败/)
    assert.deepEqual(db.state.photos, before)
    assert.deepEqual([...files.keys()], paths)
  } finally {
    wx.setStorageSync = save
  }
})
test('退出快传后迟到的配对响应不能恢复会话或写入凭据', async () => {
  const p = open('quick')
  p.onLoad()
  p.data.pin = '654321'
  const requests = []
  let reply
  wx.request = ({ url, success }) => {
    requests.push(url)
    if (url.endsWith('/pair')) reply = success
    else success({ statusCode: 200, data: {} })
  }
  const pending = p.connect('192.168.1.2:9999')
  p.onUnload()
  reply({ statusCode: 200, data: { token: 'secret_token', code: 'ABCD' } })
  await pending
  await p.refresh()
  assert.equal(requests.length, 1)
  assert.doesNotMatch(JSON.stringify(snapshot), /secret_token|654321|192\.168\.1\.2/)
})
test('空队列不触发相册授权，大尺寸水印在读取文件前拒绝', async () => {
  const p = open('export')
  p.data.list = []
  p.data.mode = 1
  await p.run(tap('start'))
  assert.match(messages.pop(), /选择照片/)
  wx.chooseMedia = ({ success }) => success({ tempFiles: [{ tempFilePath: 'missing.png' }] })
  wx.getImageInfo = async () => ({ type: 'png', width: 4001, height: 4000 })
  await p.png()
  assert.match(messages.pop(), /1600/)
})
