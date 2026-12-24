import assert from 'node:assert/strict'
import { readdirSync, statSync, readFileSync, writeFileSync } from 'node:fs'
import { loadImage } from '@napi-rs/canvas'
import { rows, json, sha } from './check.mjs'
import { surface } from './metal.mjs'
import { drawComponent } from './slices.mjs'

const root = process.argv[2], dir = 'art/round33', pack = dir + '/art.development'
const layout = json(dir + '/layout.json')
const icons = json(pack + '/resources.json').icons
const inventory = rows('core').filter((r) => r.交付轮次 === '33')
const accepted = rows('register').filter((r) => r.交付轮次 === '33' && r.状态 === '已验收')
// Keep the original trial records even when their keys ship in later packs.
const samples = rows('register').filter(r => r.试装轮次 === '27')
assert.equal(samples.length, 15)
assert.equal(new Set(samples.map(r => r.资源键)).size, 15)
for (const sample of samples) assert.equal(sha(sample.成品路径), sample.SHA256)
assert.equal(inventory.length, 64)
assert.equal(accepted.length, 64)
for (const group of rows('batches').filter(r => r.交付轮次 === '33')) {
  assert.equal(inventory.filter(r => r.批次 === group.批次).length, +group.暂估项数)
}
assert.deepEqual(Object.keys(icons), inventory.map((r) => r.资源键))
assert.deepEqual(Object.keys(layout.items), inventory.map((r) => r.资源键.split(':')[1]))
assert.equal(new Set(Object.values(layout.items).map((s) => s['en-GB'])).size, 64)
assert.equal(sha(dir + '/layout.json'), sha(root + '/development/layout.json'))
assert.deepEqual(layout.size, [40, 40])
assert.equal(layout.density, 2)
assert.equal(layout.namespace, 'art.core')
assert.equal(layout.version, '0.33.0')
const files = ['manifest.toml', 'resources.json', ...Object.values(icons)].sort()
const rebuilt = root + '/development/art.development'
assert.deepEqual(readdirSync(pack).sort(), files)
assert.deepEqual(readdirSync(rebuilt).sort(), files)
const tracked = new Set()
for (const line of readFileSync(dir + '/files.sha256', 'utf8').trim().split(/\r?\n/)) {
  const [digest, path] = line.split('  ')
  assert.equal(sha(path), digest.toLowerCase(), path)
  tracked.add(path)
}
for (const f of files) {
  assert.ok(tracked.has(pack + '/' + f), f)
  assert.equal(sha(pack + '/' + f), sha(rebuilt + '/' + f), f)
}
for (const row of inventory) {
  const key = row.资源键, id = key.split(':')[1], spec = layout.items[id]
  const record = accepted.find((s) => s.资源键 === key)
  for (const field of ['批次', '名称', '来源方式', '交付轮次']) assert.equal(record[field], row[field], id)
  assert.equal(record.使用页面或对象键, row.用途)
  assert.equal(record.归属包, 'art.development')
  assert.equal(row.来源方式, '自制')
  assert.ok([1,2,3].includes(spec.tier))
  assert.equal(spec.batch, row.批次)
  assert.equal(spec.design, row.设计条目)
  assert.equal(spec['zh-CN'], row.名称)
  assert.ok(spec['en-GB'])
  assert.equal(spec.usage, row.用途)
  assert.equal(icons[key], id + '.png')
  assert.equal(record.成品路径, pack + '/' + icons[key])
  assert.equal(record.SHA256, sha(record.成品路径))
  for (const field of ['母版路径', '来源网址或记录', '许可及证据', '验收证据'])
    assert.ok(statSync(record[field]).size, id)
}

// Render the disabled button at the smallest logical size, then measure the
// change in luminance relative to the same empty button, excluding the rim.
const spec = json('art/round29/layout.json').items.icon_button
const button = await loadImage('art/round29/art.ui/icon_button_disabled.png')
const disabled = surface(54, 54)
drawComponent(disabled, button, spec, 0, 0, 54, 54)
const background = disabled.getImageData(7, 7, 40, 40)
const light = (data, j) => 3 * data[j] + 6 * data[j+1] + data[j+2]
function muted(bitmap) {
  disabled.putImageData(background, 7, 7)
  disabled.globalAlpha = layout.disabledOpacity
  disabled.drawImage(bitmap, 7, 7, 40, 40)
  const pixels = disabled.getImageData(7, 7, 40, 40).data, mask = new Set()
  for (let i = 0; i < 1600; i++)
    if (light(pixels, i * 4) - light(background.data, i * 4) >= 400) mask.add(i)
  return mask
}
const normal = new Map(), dim = new Map(), hashes = {}, dimensions = [40, 60, 80]
for (const [id, item] of Object.entries(layout.items)) {
  hashes[id] = []
  for (const size of dimensions) {
    const path = (size === 80 ? pack : root + '/development-scales/' + size / 40) + '/' + id + '.png'
    const bitmap = await loadImage(path)
    assert.deepEqual([bitmap.width, bitmap.height], [size, size])
    hashes[id].push(sha(path))
    const c = surface(size, size)
    c.drawImage(bitmap, 0, 0)
    const pixels = c.getImageData(0, 0, size, size).data, mask = new Set()
    for (let i = 0; i < size * size; i++) {
      const alpha = pixels[i * 4 + 3], x = i % size, y = Math.floor(i / size)
      if (x === 0 || y === 0 || x === size - 1 || y === size - 1)
        assert.ok(alpha < 48, id + ' clipped at ' + size)
      if (alpha >= 128 && light(pixels, i * 4) >= 1100) mask.add(i)
    }
    assert.ok(mask.size >= size * size * 0.018, item.usage)
    if (size === 40) normal.set(id, mask)
    if (size === 80) {
      dim.set(id, muted(bitmap))
      assert.ok(dim.get(id).size >= 30, 'faint disabled icon ' + id)
    }
  }
}
for (const index of [0, 1, 2])
  assert.equal(new Set(Object.values(hashes).map((v) => v[index])).size, 64)
for (const [round, folder] of [[30, 'actions'], [31, 'systems'], [32, 'economy']])
for (const id of Object.keys(json('art/round' + round + '/layout.json').items)) {
  const c = surface(40, 40)
  const bitmap = await loadImage('art/round' + round + '/art.' + folder + '/' + id + '.png')
  c.drawImage(bitmap, 0, 0, 40, 40)
  const pixels = c.getImageData(0, 0, 40, 40).data, mask = new Set()
  for (let i = 0; i < 1600; i++)
    if (pixels[4*i+3] >= 128 && light(pixels, 4*i) >= 1100) mask.add(i)
  normal.set(id, mask)
  dim.set(id, muted(bitmap))
}
function compare(masks) {
  assert.equal(masks.size, 364)
  let within = { difference: Infinity }, cross = { difference: Infinity }, pairs = 0
  for (const id of Object.keys(layout.items)) {
    for (const [other, b] of masks) {
      const same = Object.hasOwn(layout.items, other)
      if (same && id >= other) continue
      pairs++
      const difference = masks.get(id).symmetricDifference(b).size
      const pair = [id, other]
      if (same && difference < within.difference) within = { pair, difference }
      if (!same && difference < cross.difference) cross = { pair, difference }
    }
  }
  assert.equal(pairs, 21216)
  for (const nearest of [within, cross]) assert.ok(nearest.difference >= 16, JSON.stringify(nearest))
  return { pairs, within, cross }
}
const checks = { dimensions, hashes, normal: compare(normal), disabled: compare(dim) }
writeFileSync(root + '/development.json', JSON.stringify(checks, null, 2) + '\n')
console.log('Development masks at 40 px', checks.normal, checks.disabled)
