const { test } = require('node:test')
const assert = require('node:assert/strict')
const { parseCubeLut, sampleCubeLut, applyColorAdjust, defaultColor } = require('../.build/core/lut')

const SAMPLE_INVERT_CUBE = `
TITLE "Warm Invert Demo"
LUT_3D_SIZE 2
DOMAIN_MIN 0.0 0.0 0.0
DOMAIN_MAX 1.0 1.0 1.0
1.0 1.0 1.0
0.0 1.0 1.0
1.0 0.0 1.0
0.0 0.0 1.0
1.0 1.0 0.0
0.0 1.0 0.0
1.0 0.0 0.0
0.0 0.0 0.0
`

test('解析 3D .cube 滤镜并完成三线性采样', () => {
  const lut = parseCubeLut(SAMPLE_INVERT_CUBE)
  assert.equal(lut.title, 'Warm Invert Demo')
  assert.equal(lut.size, 2)
  const [r, g, b] = sampleCubeLut(lut, 0.25, 0.5, 0.75)
  assert.ok(Math.abs(r - 0.75) < 1e-4)
  assert.ok(Math.abs(g - 0.5) < 1e-4)
  assert.ok(Math.abs(b - 0.25) < 1e-4)
})

test('拒绝 1D LUT 或截断的 .cube 文件', () => {
  assert.throws(() => parseCubeLut('LUT_1D_SIZE 2\n0 0 0\n1 1 1\n'))
  assert.throws(() => parseCubeLut('LUT_3D_SIZE 2\n0 0 0\n'))
  assert.throws(() => parseCubeLut('LUT_3D_SIZE 1\n0 0 0\n'))
})

test('9 项基础调色与滤镜强度按预期生效且默认无损直通', () => {
  const px = new Uint8ClampedArray([120, 120, 120, 255])
  applyColorAdjust(px, { ...defaultColor })
  assert.deepEqual(Array.from(px), [120, 120, 120, 255])

  applyColorAdjust(px, { ...defaultColor, exposure: 1.0, temp: 40 })
  assert.ok(px[0] > 150 && px[0] > px[2], `expected brighter & warmer: ${Array.from(px)}`)

  const lut = parseCubeLut(SAMPLE_INVERT_CUBE)
  const px2 = new Uint8ClampedArray([0, 0, 0, 255])
  applyColorAdjust(px2, { ...defaultColor, lutId: 'demo', lutStrength: 50 }, lut)
  assert.ok(Math.abs(px2[0] - 128) <= 1 && Math.abs(px2[1] - 128) <= 1 && Math.abs(px2[2] - 128) <= 1)
})
