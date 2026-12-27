const test = require('node:test'),
  assert = require('node:assert/strict')
const { exif } = require('../.build/core/exif')
const { bursts, dhash, distance } = require('../.build/core/burst')
const {
  frames,
  layouts,
  crops,
  marks,
  positions,
  captions,
  defaults,
  full,
} = require('../.build/core/types')
const { geometry, rotate, crop, aspect } = require('../.build/core/geometry')
const { layout, swap, rotateCell } = require('../.build/core/collage')
const { brandData, brands } = require('../.build/core/brands')
const { render, ink, plan } = require('../.build/core/canvasRenderer')
const { Catalog } = require('../.build/core/catalog')
const { diagnostics } = require('../.build/core/diagnostics')
const { filename } = require('../.build/core/naming')
function jpeg(le) {
  const buf = new ArrayBuffer(512),
    d = new DataView(buf),
    t = new DataView(buf, 10)
  d.setUint16(0, 0xffd8)
  d.setUint16(2, 0xffe1)
  d.setUint16(4, 508)
  d.setUint32(6 + 0, 0x45786966)
  // TIFF starts after Exif and two NUL bytes.
  t.setUint16(2, le ? 0x4949 : 0x4d4d)
  const u = (i, x) => t.setUint16(i + 2, x, le),
    l = (i, x) => t.setUint32(i + 2, x, le)
  u(2, 42)
  l(4, 8)
  u(8, 4)
  u(80, 6)
  function entry(i, k, type, v) {
    u(i, k)
    u(i + 2, type)
    l(i + 4, typeof v === 'string' ? v.length + 1 : 1)
    if (typeof v === 'string') {
      const o = 180 + i
      l(i + 8, o)
      new Uint8Array(buf, 12 + o).set(Buffer.from(v))
    } else if (Array.isArray(v)) {
      l(i + 8, 180 + i)
      l(180 + i, v[0])
      l(184 + i, v[1])
    } else if (type === 3) u(i + 8, v)
    else l(i + 8, v)
  }
  entry(10, 271, 2, 'Leica')
  entry(22, 272, 2, 'Leica M11')
  entry(34, 274, 3, 6)
  entry(46, 34665, 4, 80)
  entry(82, 42036, 2, 'Summilux')
  entry(94, 34855, 3, 800)
  entry(106, 33434, 5, [1, 250])
  entry(118, 33437, 5, [28, 10])
  entry(130, 37386, 5, [35, 1])
  entry(142, 36867, 2, '2026:11:03 12:03:45')
  return buf
}
for (const le of [true, false])
  test('JPEG APP1 EXIF ' + (le ? 'II' : 'MM'), () => {
    assert.deepEqual(exif(jpeg(le)), {
      make: 'Leica',
      model: 'Leica M11',
      orientation: 6,
      lens: 'Summilux',
      iso: 800,
      exposure: 0.004,
      aperture: 2.8,
      focal: 35,
      date: '2026:11:03 12:03:45',
    })
  })
test('截断、错误偏移和非 JPEG', () => {
  const data = jpeg(true)
  for (let i = 0; i < 512; i++) assert.deepEqual(exif(data.slice(0, i)), {})
  new DataView(data).setUint32(16, 0xffffffff, true)
  assert.deepEqual(exif(data), {})
  assert.deepEqual(exif(new ArrayBuffer(80)), {})
})
function photo(id = 'a') {
  return {
    id,
    name: '巷口.jpg',
    path: 'x',
    time: 1,
    width: 600,
    height: 400,
    meta: { model: '相机', make: 'Leica', iso: 100 },
    flag: 0,
    stars: 0,
    queue: false,
    tags: [],
    turn: 0,
    crop: { ...full },
    ratio: 0,
  }
}
test('64 位 dHash、2 秒、距离 8、留旗封面和单张边界', () => {
  const a = dhash(Array.from({ length: 72 }, (_, i) => 72 - i)),
    b = '00000000' + a.slice(8)
  assert.equal(a, '1'.repeat(64))
  assert.equal(distance(a, b), 8)
  assert.throws(() => dhash([]))
  const left = { ...photo(), hash: a },
    right = { ...photo('b'), hash: b, time: 2001, flag: 1 }
  assert.deepEqual(bursts([left, right]), [[right, left]])
  for (const change of [{ time: 2002 }, { hash: '0'.repeat(9) + a.slice(9) }, { hash: undefined }])
    assert.deepEqual(bursts([left, { ...right, ...change }]), [])
  assert.deepEqual(bursts([left]), [])
})
test('6 档裁切与四次 CW90 的坐标同步', () => {
  assert.equal(crops.length, 6)
  for (let i = 0; i < 6; i++) {
    const p = crop(photo(), i),
      r = [1.5, 1, 0.8, 1.5, 16 / 9, 2.35][i]
    assert.ok(Math.abs(aspect(p) - r) < 1e-10)
    let q = rotate(p)
    assert.ok(Math.abs(aspect(q) - 1 / r) < 1e-10)
    for (let j = 0; j < 3; j++) q = rotate(q)
    assert.equal(q.turn, 0)
    for (const k in p.crop) assert.ok(Math.abs(q.crop[k] - p.crop[k]) < 1e-10)
  }
  assert.deepEqual(rotate({ ...photo(), crop: { x: 0.1, y: 0.3, w: 0.6, h: 0.5 } }).crop, {
    x: 0.2,
    y: 0.1,
    w: 0.5,
    h: 0.6,
  })
})
const image = { width: 600, height: 400 }
function record(style = {}, kind, png) {
  const trace = []
  const c = new Proxy(
    {},
    {
      get: (o, k) => o[k] || ((...args) => trace.push([k, ...args])),
      set: (o, k, v) => {
        o[k] = v
        trace.push([k, v])
        return true
      },
    },
  )
  const photos = kind ? [photo(), photo('b'), photo('c')] : [photo()]
  const s = { photos, style: { ...defaults, ...style }, kind }
  assert.ok(plan(s).height > 0)
  render(
    c,
    s,
    photos.map(() => image),
    1,
    { width: 180, height: 40 },
    png,
  )
  assert.equal(
    trace.filter((t) => t[0] === 'save').length,
    trace.filter((t) => t[0] === 'restore').length,
  )
  assert.ok(!trace.flat().some((n) => typeof n === 'number' && !Number.isFinite(n)))
  return trace
}
test('14 种边框几何和独立绘制指令', () => {
  assert.equal(Object.keys(frames).length, 14)
  const commands = new Set()
  for (const frame in frames) {
    const g = geometry(1.5, { ...defaults, frame })
    assert.ok(g.photo.w > 0 && g.photo.h > 0 && g.height >= g.photo.h)
    const trace = record({ frame })
    assert.ok(trace.some((t) => t[0] === 'drawImage'))
    commands.add(JSON.stringify(trace))
  }
  assert.equal(commands.size, 14)
  assert.ok(record({ frame: 'popout' }).some((t) => t[0] === 'shadowBlur'))
})
test('信息条中英文、反色和七个品牌标识', () => {
  assert.equal(ink('#ffffff'), '#191715')
  assert.equal(ink('#000000'), '#ffffff')
  for (const caption of captions.keys()) {
    const trace = record({ caption, title: '黄昏 Sunset', detail: '镜头 35 mm', paper: '#111111' })
    assert.ok(trace.some((t) => t[0] === 'fillStyle' && t[1] === '#ffffff'))
    for (const s of ['黄昏 Sunset', '镜头 35 mm'])
      assert.ok(trace.some((t) => t[0] === 'fillText' && t[1].includes(s)))
  }
  assert.equal(brands.length, 7)
  for (const b of brands)
    for (const path of [brandData(b).image, brandData(b).vector])
      assert.ok(require('node:fs').existsSync('miniprogram' + path))
})
test('5 种水印、15 个方位与自定义 PNG', () => {
  assert.equal(marks.length, 5)
  assert.equal(positions.length, 15)
  for (const mark of marks.keys()) {
    const points = new Set()
    for (const position of positions.keys()) {
      const last = record({ mark, position })
        .filter((t) => t[0] === 'fillText')
        .at(-1)
      points.add(last.slice(2, 4).join('/'))
    }
    assert.equal(points.size, 15)
  }
  const png = { width: 99, height: 22 }
  assert.ok(record({}, undefined, png).some((t) => t[0] === 'drawImage' && t[1] === png))
})
test('七类拼图、横竖长图、交换、旋转和图层', () => {
  assert.equal(Object.keys(layouts).length, 7)
  for (const k in layouts) {
    for (const n of [1, 2, 3, 8, 15])
      for (const h of [true, false]) {
        const { width, height, cells } = layout(
          k,
          Array.from({ length: n }, (_, i) => (i % 2 ? 0.4 : 2.35)),
          h,
        )
        assert.equal(cells.length, n)
        for (const c of cells) {
          assert.ok(Object.values(c).every(Number.isFinite))
          assert.ok(
            c.w > 0 &&
              c.h > 0 &&
              c.x >= 0 &&
              c.y >= 0 &&
              c.x + c.w <= width + 0.01 &&
              c.y + c.h <= height + 0.01,
          )
        }
      }
    assert.ok(record({}, k).filter((t) => t[0] === 'drawImage').length >= 3)
  }
  const a = layout('freeform', [1, 2], false, [{ angle: 7, z: 22 }]).cells
  assert.equal(a[0].z, 22)
  assert.equal(rotateCell(a[0]).angle, 97)
  assert.deepEqual(swap(a, 0, 1), [a[1], a[0]])
})
test('组合筛选、目录持久化、模板快照与历史上限', () => {
  let data
  const adapter = { save: (s) => (data = structuredClone(s)), load: () => data }
  const c = new Catalog(adapter)
  c.state.photos = [photo(), { ...photo('b'), time: 300, name: 'B.jpg', stars: 5 }]
  c.update(['a'], { queue: true, flag: 1 })
  c.tag(['a'], '建筑')
  c.collect('收藏', ['a'])
  c.preset('默认', defaults)
  for (let i = 0; i < 40; i++) c.record('传输' + i)
  const r = new Catalog(adapter)
  assert.equal(r.list('建筑', 1, 0, 0)[0].id, 'a')
  assert.equal(r.list('', 2)[0].id, 'b')
  assert.equal(r.list('', 3).length, 1)
  assert.equal(r.list('', 0, 1)[0].id, 'a')
  assert.equal(r.list('', 0, 2)[0].id, 'b')
  assert.equal(r.state.presets[0].style.frame, 'brand')
  assert.equal(r.state.history.length, 30)
  assert.equal(r.state.history[29], '传输10')
})
test('命名模板清理路径，诊断仅输出白名单', () => {
  const name = filename('{name}/{date}/{camera}/{border}/{index}', photo(), 'film', 1, 'jpg')
  assert.match(name, /^巷口_\d{4}-\d\d-\d\d_相机_film_002.jpg$/)
  const privateData = {
    ip: '192.168.1.2',
    pin: '339958',
    token: 'exampleSecret',
    path: '/tmp/private.jpg',
  }
  const report = diagnostics({ count: 4, queue: 2, dark: true, ...privateData })
  for (const secret of Object.values(privateData)) assert.ok(!report.includes(secret))
})
