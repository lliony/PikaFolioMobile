const { test } = require('node:test')
const assert = require('node:assert/strict')
let page
global.Page = (p) => {
  page = p
  p.setData = function (data, cb) {
    Object.assign(this.data, data)
    cb?.()
  }
}
global.wx = {
  getStorageSync() {},
  setStorageSync() {},
  getFileSystemManager: () => ({}),
  getWindowInfo: () => ({ windowWidth: 375, windowHeight: 812, pixelRatio: 2, statusBarHeight: 20 }),
  getMenuButtonBoundingClientRect: () => ({ bottom: 56 }),
  showToast() {},
  createSelectorQuery: () => ({
    select() {
      return this
    },
    node() {
      return this
    },
    exec() {},
  }),
}
const { db } = require('../.build/services/store')
const media = require('../.build/services/media'),
  canvas = require('../.build/services/canvas')
const tap = (k, i) => ({ currentTarget: { dataset: { k, i } } })
test('首次启动示例、批量选择独立于导出队列、暗房星标与旋转', () => {
  require('../.build/pages/gallery/gallery')
  page.onShow()
  assert.equal(page.data.count, 3)
  assert.equal(page.data.total, 5)
  page.multi()
  page.tap({ currentTarget: { dataset: { id: 'demo4' } } })
  assert.equal(page.data.count, 3)
  page.act(tap('add'))
  assert.equal(page.data.count, 4)
  require('../.build/pages/viewer/viewer')
  page.onLoad({ id: 'demo4' })
  page.tool(tap('rotate'))
  assert.equal(page.data.p.turn, 1)
  page.rate({ currentTarget: { dataset: { n: 4 } } })
  assert.equal(page.data.p.stars, 4)
  page.queue()
  assert.equal(db.state.photos[4].queue, false)
})
test('相册权限拒绝后取消，或从系统设置恢复', async () => {
  wx.getSetting = async () => ({ authSetting: { 'scope.writePhotosAlbum': false } })
  wx.showModal = async () => ({ confirm: false })
  assert.equal(await media.permission(), false)
  wx.showModal = async () => ({ confirm: true })
  wx.openSetting = async () => ({ authSetting: { 'scope.writePhotosAlbum': true } })
  assert.equal(await media.permission(), true)
})
test('单图覆写、暂停、继续与逐项重试不重复保存', async () => {
  require('../.build/pages/export/export')
  page.onShow()
  page.scope()
  page.edit({ frame: 'poster' })
  assert.equal(db.state.photos[0].override.frame, 'poster')
  assert.equal(db.state.style.frame, 'brand')
  page.show()
  const calls = []
  media.permission = async () => true
  canvas.output = async (s) => s.photos[0].id
  media.save = async (path) => {
    calls.push(path)
    if (calls.length === 1) page.pause()
    if (calls.length === 2) throw Error('存储失败')
  }
  await page.run(tap('start'))
  assert.equal(page.data.paused, true)
  assert.equal(page.data.done, 1)
  await page.run(tap('continue'))
  assert.deepEqual(page.data.failed, [1])
  assert.equal(page.data.done, 2)
  await page.run(tap('retry', 1))
  assert.deepEqual(calls, ['demo0', 'demo1', 'demo2', 'demo1'])
  assert.equal(page.data.done, 3)
  assert.deepEqual(page.data.failed, [])
})
