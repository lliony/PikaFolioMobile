const { test } = require('node:test')
const assert = require('node:assert/strict')
const {
  USAGE_ORIGIN,
  USAGE_PLATFORM,
  USAGE_BUILD,
  USAGE_ROUTES,
  USAGE_FEATURES,
  UsageEngine,
  UsageController,
  beijingDay,
  shiftBeijingDay,
  sanitizeUsageMeta,
} = require('../.build/core/usage')

function deterministicHex() {
  let seq = 1
  return (bytes) => {
    const n = (seq++).toString(16).padStart(8, '0')
    return n.repeat(Math.ceil((bytes * 2) / 8)).slice(0, bytes * 2)
  }
}

function accept(engine) {
  const job = engine.nextJob()
  assert.ok(job, 'expected pending job')
  let reply
  if (job.route === USAGE_ROUTES.register) {
    reply = { status: 'accepted', epoch: job.body.epoch }
  } else if (job.route === USAGE_ROUTES.revoke) {
    reply = { status: 'revoked' }
  } else if (job.route === USAGE_ROUTES.delete) {
    reply = { status: 'deleted' }
  } else if (job.route === USAGE_ROUTES.collect) {
    reply = { results: job.body.items.map(() => ({ status: 'accepted' })) }
  } else {
    throw new Error('unexpected route ' + job.route)
  }
  assert.equal(engine.confirm(job, reply), true)
  return job
}

test('默认关闭：不生成标识、不入队、不上报', () => {
  const t = Date.parse('2026-12-27T15:59:59.000Z')
  const engine = new UsageEngine(undefined, { randomHex: deterministicHex() })
  assert.equal(engine.ready(t), false)
  assert.equal(engine.active(t), false)
  assert.equal(engine.mark('view', t), false)
  assert.equal(engine.requestDelete(), false)
  assert.equal(engine.nextJob(), null)
  assert.deepEqual(engine.state, { current: null, retired: [] })
  const st = engine.status(true)
  assert.equal(st.basic, false)
  assert.equal(st.features, false)
  assert.equal(st.canDelete, false)
  assert.equal(st.pending, false)
})

test('北京时间跨日、启动去重与运行中授权不补发 app_ready', () => {
  const t1 = Date.parse('2026-12-27T15:59:59.000Z')
  const t2 = Date.parse('2026-12-27T16:00:00.000Z')
  assert.equal(beijingDay(t1), '2026-12-27')
  assert.equal(beijingDay(t2), '2026-12-28')
  assert.equal(shiftBeijingDay(t2, -6), '2026-12-22')

  const engine = new UsageEngine(undefined, { randomHex: deterministicHex() })
  assert.equal(engine.configure(true, false, t1), true)
  assert.equal(engine.ready(t1), false)
  assert.equal(engine.mark('rate', t1), false)

  const reg = accept(engine)
  assert.equal(reg.route, USAGE_ROUTES.register)
  assert.equal(reg.body.domain, 'desktop')
  assert.equal(reg.body.features, false)
  assert.equal(reg.body.version, 1)

  const batch1 = accept(engine)
  assert.equal(batch1.body.schema_version, 1)
  assert.equal(batch1.body.items.length, 1)
  assert.equal(batch1.body.items[0].kind, 'foreground_active')
  assert.equal(batch1.body.items[0].platform, USAGE_PLATFORM)
  assert.equal(batch1.body.items[0].build, USAGE_BUILD)

  // 模拟冷重启
  const reloaded = UsageEngine.fromJson(engine.toJson(), { randomHex: deterministicHex() })
  assert.equal(reloaded.ready(t1), true)
  assert.equal(reloaded.ready(t1), false)
  assert.equal(reloaded.active(t1), false)
  assert.equal(reloaded.active(t2), true)

  const batch2 = accept(reloaded)
  assert.equal(batch2.body.items[0].kind, 'app_ready')
  assert.equal(batch2.body.items[1].kind, 'foreground_active')
  assert.equal(batch2.body.items[1].first_day, '2026-12-27')
  assert.equal(reloaded.nextJob(), null)
})

test('授权轮换保留旧基础事件，且日汇总仅含 7 项移动端功能与合法明细', () => {
  const t1 = Date.parse('2026-12-27T15:59:59.000Z')
  const t2 = Date.parse('2026-12-27T16:00:00.000Z')
  const engine = new UsageEngine(undefined, { randomHex: deterministicHex() })
  engine.configure(true, false, t1)
  engine.configure(true, true, t2)

  const regBasic = accept(engine)
  assert.equal(regBasic.body.epoch, 1)
  assert.equal(regBasic.body.features, false)

  const priorBatch = accept(engine)
  assert.equal(priorBatch.body.items.length, 1)
  assert.equal(priorBatch.body.items[0].kind, 'foreground_active')

  const regFeat = accept(engine)
  assert.equal(regFeat.body.epoch, 2)
  assert.equal(regFeat.body.features, true)
  assert.notEqual(regFeat.body.write, regBasic.body.write)

  // 模拟在途响应期间发生计数与敏感路径传入
  const inflight = engine.nextJob()
  assert.equal(inflight.route, USAGE_ROUTES.collect)
  for (const f of USAGE_FEATURES) {
    engine.mark(f, t2, '/private/DCIM/IMG_9999.DNG')
  }
  engine.mark('export', t2, 'brand')
  engine.mark('export', t2, 'mixed')
  engine.mark('collage', t2, 'horizontal')
  engine.mark('collage', t2, 'backdrop-strip')

  assert.equal(
    engine.confirm(inflight, { results: [{ status: 'accepted' }, { status: 'duplicate' }] }),
    true,
  )

  const nextBatch = accept(engine)
  const raw = JSON.stringify(nextBatch.body)
  assert.equal(raw.includes('DCIM'), false)
  assert.equal(raw.includes('IMG_9999'), false)
  const snap = nextBatch.body.items[0]
  assert.equal(snap.kind, 'feature_day')
  assert.equal(snap.day, '2026-12-28')
  assert.equal(snap.rule_version, 1)
  assert.deepEqual(Object.keys(snap.counts).sort(), [...USAGE_FEATURES].sort())
  for (const forbidden of ['mask', 'retouch', 'remove', 'assistant']) {
    assert.equal(Object.prototype.hasOwnProperty.call(snap.counts, forbidden), false)
  }
  assert.equal(snap.counts.export, 3)
  assert.deepEqual(snap.frame, { unknown: 1, brand: 1, mixed: 1 })
  assert.equal(snap.counts.collage, 3)
  assert.deepEqual(snap.layout, { unknown: 1, strip: 1, 'backdrop-strip': 1 })
})

test('设备型号与系统版本清洗、截断及仅随启动/活跃事件上报', () => {
  assert.equal(sanitizeUsageMeta('  iPhone 15 Pro\n\t', 64), 'iPhone 15 Pro')
  assert.equal(sanitizeUsageMeta('Xiaomi\x00 14\x1f  Ultra\x7f', 64), 'Xiaomi 14 Ultra')
  assert.equal(sanitizeUsageMeta(' \x00\x07\n ', 64), undefined)
  assert.equal(sanitizeUsageMeta('A'.repeat(80), 64).length, 64)
  assert.equal(sanitizeUsageMeta('Android ' + '9'.repeat(40), 32).length, 32)

  const t = Date.parse('2026-12-28T04:00:00.000Z')
  const engine = new UsageEngine(undefined, {
    randomHex: deterministicHex(),
    device: 'Xiaomi 14\x00\n',
    osVersion: '  Android 15\r',
  })
  engine.configure(true, true, t)
  accept(engine)
  const batch = accept(engine)
  const active = batch.body.items.find((i) => i.kind === 'foreground_active')
  const feat = batch.body.items.find((i) => i.kind === 'feature_day')
  assert.equal(active.device, 'Xiaomi 14')
  assert.equal(active.os_version, 'Android 15')
  assert.equal(Object.prototype.hasOwnProperty.call(feat, 'device'), false)
  assert.equal(Object.prototype.hasOwnProperty.call(feat, 'os_version'), false)

  // 未提供设备信息时不输出空字段
  const emptyEngine = new UsageEngine(undefined, { randomHex: deterministicHex() })
  emptyEngine.configure(true, false, t)
  accept(emptyEngine)
  const emptyBatch = accept(emptyEngine)
  assert.equal(Object.prototype.hasOwnProperty.call(emptyBatch.body.items[0], 'device'), false)
  assert.equal(Object.prototype.hasOwnProperty.call(emptyBatch.body.items[0], 'os_version'), false)
})

test('HTTP 协议校验：401 自动重新注册、6 天裁剪、撤回与删除闭环', async () => {
  let now = Date.parse('2026-12-28T04:00:00.000Z')
  let saved = ''
  const requests = []
  let collectCount = 0
  let seenSubject = ''
  let seenManage = ''
  let seenDeletion = ''
  let seenWriter = ''

  const controller = new UsageController({
    storage: {
      load: () => saved || undefined,
      save: (raw) => {
        saved = raw
        return true
      },
    },
    http: {
      async post(url, bearer, body) {
        assert.ok(url.startsWith(USAGE_ORIGIN))
        const route = url.slice(USAGE_ORIGIN.length)
        requests.push({ route, bearer, body })
        if (route === USAGE_ROUTES.register) {
          assert.equal(body.domain, 'desktop')
          assert.equal(body.version, 1)
          assert.match(bearer, /^[a-f0-9]{32,64}$/)
          assert.match(body.subject, /^[a-f0-9]{32,64}$/)
          assert.match(body.write, /^[a-f0-9]{32,64}$/)
          assert.match(body.deletion, /^[a-f0-9]{32,64}$/)
          assert.equal(new Set([bearer, body.subject, body.write, body.deletion]).size, 4)
          seenSubject = body.subject
          seenManage = bearer
          seenDeletion = body.deletion
          seenWriter = body.write
          return { statusCode: 200, data: { status: 'accepted', epoch: body.epoch } }
        }
        if (route === USAGE_ROUTES.collect) {
          assert.equal(bearer, seenWriter)
          collectCount++
          if (collectCount === 1) {
            return { statusCode: 401, data: { error: 'invalid_credential' } }
          }
          for (const item of body.items) {
            if (item.kind === 'feature_day') {
              assert.equal(Object.prototype.hasOwnProperty.call(item, 'device'), false)
              assert.equal(Object.prototype.hasOwnProperty.call(item, 'os_version'), false)
            } else {
              assert.equal(item.device, 'iPhone 15 Pro')
              assert.equal(item.os_version, 'iOS 18.1')
            }
          }
          return {
            statusCode: 200,
            data: { results: body.items.map(() => ({ status: 'accepted' })) },
          }
        }
        if (route === USAGE_ROUTES.revoke) {
          assert.equal(bearer, seenManage)
          assert.deepEqual(body, {
            domain: 'desktop',
            subject: seenSubject,
            deletion: seenDeletion,
          })
          return { statusCode: 200, data: { status: 'revoked' } }
        }
        if (route === USAGE_ROUTES.delete) {
          assert.equal(bearer, seenDeletion)
          assert.deepEqual(body, { domain: 'desktop', subject: seenSubject })
          return { statusCode: 200, data: { status: 'deleted' } }
        }
        throw new Error('unexpected route ' + route)
      },
    },
    clock: () => now,
    randomHex: deterministicHex(),
    device: 'iPhone 15 Pro',
    osVersion: 'iOS 18.1',
  })

  // 离线 8 天队列裁剪测试
  controller.engine.configure(true, true, now)
  for (let i = 1; i <= 8; i++) {
    controller.engine.active(now + i * 86_400_000)
  }
  now += 8 * 86_400_000
  assert.equal(controller.engine.prune(now), true)
  assert.equal(controller.engine.state.current.grant.events.length, 7)
  assert.equal(controller.engine.state.current.snapshots.length, 7)

  // 依次执行：注册 -> 401 -> 重新注册 -> 上报确认
  assert.equal(await controller.pumpOnce(), true) // register
  assert.equal(await controller.pumpOnce(), false) // collect -> 401
  assert.equal(await controller.pumpOnce(), true) // re-register
  assert.equal(await controller.pumpOnce(), true) // collect -> 200
  assert.equal(controller.status().pending, false)

  // 删除：先撤回再删除
  const deletingSt = controller.requestDelete()
  assert.equal(deletingSt.basic, false)
  assert.equal(deletingSt.deleting, true)
  await controller.flush()
  const finalSt = controller.status()
  assert.equal(finalSt.canDelete, false)
  assert.equal(finalSt.revoking, false)
  assert.equal(finalSt.deleting, false)
  assert.equal(finalSt.pending, false)
  assert.deepEqual(
    requests.map((r) => r.route),
    [
      USAGE_ROUTES.register,
      USAGE_ROUTES.collect,
      USAGE_ROUTES.register,
      USAGE_ROUTES.collect,
      USAGE_ROUTES.revoke,
      USAGE_ROUTES.delete,
    ],
  )
})
