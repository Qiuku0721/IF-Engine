import assert from 'node:assert/strict'
import { readdirSync, statSync, writeFileSync, readFileSync } from 'node:fs'
import { loadImage } from '@napi-rs/canvas'
import { json, rows, sha } from './check.mjs'
import { styles, surface } from './metal.mjs'
import { drawComponent } from './slices.mjs'

const root = process.argv[2],
  dir = 'art/round29',
  pack = dir + '/art.ui'
const layout = json(dir + '/layout.json'),
  images = json(pack + '/resources.json').images
for (const line of readFileSync(dir + '/files.sha256', 'utf8')
  .trim()
  .split(/\r?\n/)) {
  const [digest, path] = line.split('  ')
  assert.equal(sha(path), digest.toLowerCase(), path)
}
const inventory = rows('core').filter((r) => r.交付轮次 === '29')
const accepted = rows('register').filter((r) => r.交付轮次 === '29' && r.状态 === '已验收')
assert.equal(accepted.length, 108)
assert.equal(layout.density, 2)
assert.equal(layout.namespace, 'art.core')
assert.equal(sha(dir + '/layout.json'), sha(root + '/components/layout.json'))
assert.deepEqual(
  Object.keys(layout.items),
  inventory.map((r) => r.资源键.split(':')[1]),
)
const files = ['manifest.toml', 'resources.json', ...Object.values(images)].sort()
assert.deepEqual(readdirSync(pack).sort(), files)
assert.deepEqual(readdirSync(root + '/components/art.ui').sort(), files)
for (const file of files)
  assert.equal(sha(pack + '/' + file), sha(root + '/components/art.ui/' + file), file)
const hashes = {},
  keys = new Set()
let controls = 0,
  stretched = 0
for (const item of inventory) {
  const id = item.资源键.split(':')[1],
    spec = layout.items[id]
  const {
    size: [w, h],
    states,
    slice,
    padding: [l, t, r, b],
  } = spec
  const row = accepted.find((a) => a.资源键 === item.资源键)
  for (const k of ['批次', '名称', '来源方式', '交付轮次']) assert.equal(row[k], item[k])
  assert.equal(row.成品路径, pack + '/' + id + '.png')
  assert.equal(row.SHA256, sha(row.成品路径))
  for (const k of ['母版路径', '来源网址或记录', '许可及证据', '验收证据'])
    assert.ok(statSync(row[k]).size)
  assert.ok(l + r < w && t + b < h && spec.padding.every((n) => n >= 0), id)
  if (slice) assert.ok(slice.length === 4 && slice.every((n) => n > 0 && Number.isInteger(n)))
  assert.equal(states.normal, id)
  if (states.focus || item.批次 === 'A03-2') {
    assert.deepEqual(Object.keys(states), styles, id)
    controls++
  }
  for (const key of Object.values(states)) {
    assert.ok(!keys.has(key))
    keys.add(key)
    assert.equal(images['art.core:' + key], key + '.png')
    const sizes = []
    for (const density of [1, 1.5, 2]) {
      const file = (density === 2 ? pack : root + '/scales/' + density) + '/' + key + '.png'
      const src = await loadImage(file)
      assert.deepEqual([src.width, src.height], [w * density, h * density], key)
      sizes.push(sha(file))
      const dw = slice ? w + 84 : w,
        dh = slice ? h + 16 : h
      const c = surface(dw, dh, density)
      drawComponent(c, src, spec, 0, 0, dw, dh)
      if (slice) stretched++
      const pixels = c.getImageData(0, 0, c.canvas.width, c.canvas.height).data
      const alpha = (x, y) =>
        pixels[4 * (Math.floor(y * density) * c.canvas.width + Math.floor(x * density)) + 3]
      assert.ok(
        pixels.some((a, i) => i % 4 === 3 && a > 100),
        key + ' blank',
      )
      if (
        [
          'image_frame',
          'flag_frame',
          'portrait_frame',
          'minimap',
          'group_box',
          'viewport',
        ].includes(id)
      ) {
        assert.equal(alpha(dw / 2, dh / 2), 0, key)
        for (const [x, y] of [
          [2.8, dh / 2],
          [dw - 2.8, dh / 2],
          [dw / 2, 2.8],
          [dw / 2, dh - 2.8],
        ])
          assert.ok(alpha(x, y) > 90, key + ' broken edge')
      }
      if (
        [
          'agenda_frame',
          'action_button',
          'seat_card',
          'resource_bar',
          'modal_frame',
          'table_cell',
        ].includes(id)
      ) {
        for (let x = 6; x < dw - 6; x++) assert.ok(alpha(x, dh / 2) > 180, key + ' vertical gap')
        for (let y = 6; y < dh - 6; y++) assert.ok(alpha(dw / 2, y) > 180, key + ' horizontal gap')
      }
    }
    hashes[key] = sizes
  }
}
assert.equal(controls, 50)
assert.equal(keys.size, 370)
assert.equal(Object.keys(images).length, keys.size)
for (const i of [0, 1, 2])
  assert.equal(new Set(Object.values(hashes).map((row) => row[i])).size, keys.size)
const results = { controls, stretched, densities: [1, 1.5, 2], hashes }
writeFileSync(root + '/components.json', JSON.stringify(results, null, 2) + '\n')
console.log(
  controls,
  'six-state controls,',
  keys.size,
  'unique images at each density,',
  stretched,
  'stretch checks',
)
