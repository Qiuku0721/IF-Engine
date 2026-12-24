import assert from 'node:assert/strict'
import { readdirSync, statSync, writeFileSync, readFileSync } from 'node:fs'
import { loadImage } from '@napi-rs/canvas'
import { rows, json, sha, art } from './check.mjs'
import { surface } from './metal.mjs'
import { outlines, source } from './action-layers.mjs'

const root = process.argv[2],
  dir = 'art/round30',
  pack = dir + '/art.actions'
const layout = json(dir + '/layout.json')
const icons = json(pack + '/resources.json').icons
const inventory = rows('core').filter((r) => r.交付轮次 === '30')
const accepted = rows('register').filter((r) => r.交付轮次 === '30' && r.状态 === '已验收')
assert.equal(inventory.length, 96)
assert.equal(accepted.length, 96)
assert.deepEqual(
  Object.keys(icons),
  inventory.map((r) => r.资源键),
)
assert.deepEqual(
  Object.keys(layout.items),
  inventory.map((r) => r.资源键.split(':')[1]),
)
assert.equal(sha(dir + '/layout.json'), sha(root + '/actions/layout.json'))
assert.deepEqual(layout.size, [40, 40])
assert.equal(layout.density, 2)
assert.equal(layout.namespace, 'art.core')
const licenses = ['Feather-LICENSE.txt', 'Lucide-LICENSE.txt']
const files = ['manifest.toml', 'resources.json', ...licenses, ...Object.values(icons)].sort()
assert.deepEqual(readdirSync(pack).sort(), files)
assert.deepEqual(readdirSync(root + '/actions/art.actions').sort(), files)
for (const f of files) assert.equal(sha(pack + '/' + f), sha(root + '/actions/art.actions/' + f), f)
for (const f of licenses) assert.equal(sha(pack + '/' + f), sha(art + '/sources/' + f), f)
assert.equal(sha(pack + '/zoom_in.png'), sha(art + '/art.core/zoom_in.png'))
const manifest = readFileSync(dir + '/files.sha256', 'utf8')
  .trim()
  .split(/\r?\n/)
const tracked = new Set()
for (const line of manifest) {
  const [digest, path] = line.split('  ')
  assert.equal(sha(path), digest.toLowerCase(), path)
  tracked.add(path)
}
const hashes = {},
  masks = new Map(),
  dimensions = [40, 60, 80]
for (const item of inventory) {
  const id = item.资源键.split(':')[1],
    spec = layout.items[id]
  const record = accepted.find((r) => r.资源键 === item.资源键)
  for (const k of ['批次', '名称', '来源方式', '交付轮次']) assert.equal(record[k], item[k], id)
  assert.equal(spec.batch, item.批次)
  assert.equal(spec['zh-CN'], item.名称)
  assert.ok(spec['en-GB'])
  assert.equal(spec.usage, item.用途)
  assert.equal(record.归属包, 'art.actions')
  assert.equal(icons[item.资源键], id + '.png')
  assert.equal(record.成品路径, pack + '/' + id + '.png')
  assert.equal(record.SHA256, sha(record.成品路径))
  for (const k of ['母版路径', '来源网址或记录', '许可及证据', '验收证据'])
    assert.ok(statSync(record[k]).size, id)
  if (item.来源方式 === '加工') {
    assert.equal(spec.outline.path, source(id) + '.svg')
    assert.equal(sha(spec.outline.path), spec.outline.sha256)
    assert.deepEqual(spec.outline.contributors, json(source(id) + '.json').contributors)
    assert.ok(spec.outline.url.endsWith('/0.468.0/icons/' + outlines[id] + '.svg'))
    for (const ext of ['.svg', '.json']) assert.ok(tracked.has(source(id) + ext))
  } else assert.equal(spec.outline, undefined)
  hashes[id] = []
  for (const size of dimensions) {
    const file = (size === 80 ? pack : root + '/action-scales/' + size / 40) + '/' + id + '.png'
    const bitmap = await loadImage(file)
    assert.deepEqual([bitmap.width, bitmap.height], [size, size])
    const c = surface(size, size)
    c.drawImage(bitmap, 0, 0)
    const data = c.getImageData(0, 0, size, size).data,
      mask = new Set()
    for (let i = 0; i < size * size; i++) {
      const [r, g, b, a] = data.subarray(4 * i, 4 * i + 4)
      const x = i % size,
        y = Math.floor(i / size)
      if (x === 0 || y === 0 || x === size - 1 || y === size - 1)
        assert.ok(a < 48, id + ' clipped at ' + size)
      if (a >= 128 && r * 3 + g * 6 + b >= 1100) mask.add(i)
    }
    assert.ok(mask.size >= size * size * 0.018, id + ' insufficient visible detail')
    if (size === 40) masks.set(id, mask)
    hashes[id].push(sha(file))
  }
}
assert.equal(new Set(Object.values(outlines)).size, 32)
for (const i of [0, 1, 2]) assert.equal(new Set(Object.values(hashes).map((h) => h[i])).size, 96)
// Compare light strokes without hue so red and brass variants alone cannot pass.
let closest = { difference: Infinity }
for (const [id, mask] of masks)
  for (const [other, b] of masks)
    if (id < other) {
      const diff = mask.symmetricDifference(b).size
      if (diff < closest.difference) closest = { pair: [id, other], difference: diff }
    }
assert.ok(closest.difference >= 16, JSON.stringify(closest))
const m = (id) => masks.get(id)
const on = (id, x, y) => m(id).has(x + 40 * y)
assert.ok(on('plus', 20, 20) && !on('plus', 25, 15) && !on('close', 20, 12))
for (const [id, x, y] of [
  ['back', 25, 15],
  ['up', 25, 25],
  ['info', 25, 17],
  ['search', 32, 26],
])
  assert.ok(!on(id, x, y), id + ' joined strokes')
assert.ok(m('speed_low').size < m('speed_mid').size && m('speed_mid').size < m('speed_high').size)
writeFileSync(
  root + '/actions.json',
  JSON.stringify({ dimensions, hashes, closest }, null, 2) + '\n',
)
console.log(masks.size, 'unique icons at each density. Closest 40px masks', closest)
