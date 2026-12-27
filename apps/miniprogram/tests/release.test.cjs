const { test } = require('node:test')
const assert = require('node:assert/strict')
const { readFileSync } = require('node:fs')
const { Catalog } = require('../.build/core/catalog')
const { draw, node } = require('../.build/services/canvas')
global.wx = {
  getStorageSync() {},
  setStorageSync() {},
  getFileSystemManager: () => ({}),
  getWindowInfo: () => ({ windowWidth: 320, windowHeight: 568 }),
  getMenuButtonBoundingClientRect: () => ({ bottom: 56 }),
}
const { db } = require('../.build/services/store')

test('所有页面和组件的 WXML 事件均有处理方法', () => {
  let methods
  global.Page = (p) => {
    methods = p
  }
  global.Component = (c) => {
    methods = c.methods
  }
  const app = require('../miniprogram/app.json')
  for (const path of [...app.pages, ...Object.values(app.usingComponents)]) {
    require('../.build/' + path)
    const xml = readFileSync('miniprogram/' + path + '.wxml', 'utf8')
    for (const [, name] of xml.matchAll(/\s(?:capture-)?(?:bind|catch):?[\w-]+=["']([^"']+)["']/g))
      assert.equal(typeof methods[name], 'function', path + ' ' + name)
  }
})
test('损坏的草稿不能覆盖队列或突破画布上限', () => {
  for (const slots of [42, [null], []]) {
    const c = new Catalog({ load: () => ({ ...db.state, draft: { slots, limit: 999999 } }) })
    assert.equal(c.studio(db.state.photos).limit, 2048)
    assert.equal(c.studio(db.state.photos).list.length, 5)
  }
})
test('画布节点缺失时明确失败', async () => {
  wx.createSelectorQuery = () => ({
    select() {
      return this
    },
    node(callback) {
      callback(null)
      return this
    },
    exec() {},
  })
  await assert.rejects(node('preview'), /画布不可用/)
})
test('拼图逐张解码，过期预览停止加载后续原图', async () => {
  let loads = 0
  const canvas = {
    createImage: () => ({
      set src(value) {
        loads++
        this.onload()
      },
    }),
  }
  await draw(canvas, { photos: db.state.photos, style: db.state.style }, 1024, () => loads === 0)
  assert.equal(loads, 1)
})
test('大图拼图先按像素预算缩小再绘制', async () => {
  const sizes = []
  wx.createOffscreenCanvas = ({ width, height }) => {
    sizes.push(width * height)
    return { width, height, getContext: () => ({ drawImage() {} }) }
  }
  const canvas = {
    createImage: () => ({
      width: 6000,
      height: 4000,
      set src(value) {
        this.onload()
      },
    }),
    getContext: () => new Proxy({}, { get: () => () => {} }),
  }
  await draw(canvas, { photos: db.state.photos, kind: 'grid', style: db.state.style }, 1024)
  assert.equal(sizes.length, 5)
  assert.ok(sizes.reduce((a, b) => a + b) <= 2 * 1024 ** 2)
})
