const { test } = require('node:test')
const assert = require('node:assert/strict')
const { createHash } = require('node:crypto')
const { QuickTransfer, batch } = require('../.build/core/quickTransfer')
const address = 'http://192.168.1.12:8080',
  item = { id: 'abc', name: '相片.jpg', size: 3 }
const data = new Uint8Array([9, 8, 7]).buffer
function mock(overrides = {}) {
  const calls = []
  const routes = {
    pair: { code: 'A1', token: 't-ok' },
    status: { approved: true, upload: true, download: false },
    'shares/current': [item],
    'shares/current/files/abc/original': data,
    transfers: { id: 'job', files: [{ id: 'f', offset: 0 }] },
    'transfers/job/complete': 1,
    ...overrides,
  }
  const http = {
    async request(url, method, token, body, binary) {
      const path = url.slice((address + '/api/v1/').length)
      assert.equal(url, address + '/api/v1/' + path)
      assert.equal(token, path === 'pair' ? '' : 't-ok')
      calls.push({ path, method, token, body, binary })
      if (routes[path] instanceof Error) throw routes[path]
      return routes[path]
    },
  }
  return { calls, http, client: new QuickTransfer(http, address) }
}
test('配对、状态、文件列表与批量拉取失败隔离', async () => {
  const { client, calls } = mock()
  await assert.rejects(client.files())
  assert.equal(await client.pair('0271'), 'A1')
  assert.deepEqual(calls[0].body, { name: 'PikaFolio Mobile', pin: '0271', secret: '' })
  assert.deepEqual(await client.status(), { approved: true, upload: true, download: false })
  assert.deepEqual(await client.files(), [item])
  const status = []
  await batch(
    [{ ...item, size: 7 }, item],
    async (f) => assert.deepEqual(await client.download(f), data),
    (_, ok) => status.push(ok),
  )
  assert.deepEqual(status, [false, true])
  assert.equal(calls.at(-1).binary, true)
})
test('二维码密钥、非法公网地址和危险文件名', async () => {
  const { http, calls } = mock()
  await new QuickTransfer(http, address + '/#abc_23').pair('')
  assert.equal(calls[0].body.secret, 'abc_23')
  for (const addr of [
    'https://host:5',
    '8.8.8.8:90',
    '192.168.300.1:80',
    '10.0.0.1:0',
    '10.0.0.1:9/..',
    '0172.16.0.1:80',
  ])
    assert.throws(() => new QuickTransfer(http, addr))
  const { client } = mock({ 'shares/current': [{ ...item, name: '../path' }] })
  await assert.rejects(client.pair('bad'))
  await client.pair('12')
  await assert.rejects(client.files())
  await assert.rejects(client.download({ ...item, id: '../x' }))
})
for (const [mode, name] of Object.entries({
  original: '相片.jpg',
  preview: '相片-2048.jpg',
  rendered: '相片-PikaFolio.jpg',
})) {
  test('上传规格 ' + mode + ' 校验哈希、分块和完成响应', async () => {
    const { client, calls } = mock()
    await client.pair('12')
    await client.upload(item.name, mode, async (requested) => {
      assert.equal(requested, mode)
      return data
    })
    assert.deepEqual(calls[1].body, [
      { name, size: 3, hash: createHash('sha256').update(Buffer.from(data)).digest('hex') },
    ])
    assert.equal(calls[2].method, 'PUT')
    assert.equal(calls[2].path, 'transfers/job/files/f/chunks/0')
    assert.deepEqual(calls[2].body, data)
    assert.equal(calls.at(-1).method, 'POST')
  })
}
test('断点续传跳过已接收的 4 MiB', async () => {
  const offset = 4 * 1024 * 1024,
    { client, calls } = mock({ transfers: { id: 'job', files: [{ id: 'f', offset }] } })
  await client.pair('1')
  await client.upload(item.name, 'original', async () => new ArrayBuffer(offset + 11))
  assert.equal(calls[2].body.byteLength, 11)
  assert.equal(calls[2].path, 'transfers/job/files/f/chunks/1')
})
test('非法续传偏移、上传失败、完成数量不符均拒绝', async () => {
  for (const overrides of [
    { transfers: { id: 'job', files: [{ id: 'f', offset: 1 }] } },
    { 'transfers/job/complete': 0 },
    { 'transfers/job/files/f/chunks/0': Error('断网') },
  ]) {
    const { client } = mock(overrides)
    await client.pair('1')
    await assert.rejects(client.upload(item.name, 'original', async () => data))
  }
})
