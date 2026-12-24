import { readFileSync, statSync } from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'

export const art = 'art/round27',
  pack = art + '/art.core'
export const json = (file) => JSON.parse(readFileSync(file, 'utf8'))
export const layout = json(art + '/layout.json')
export const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex')
export function rows(file) {
  // These project sheets deliberately use plain fields, with no embedded commas.
  const [header, ...lines] = readFileSync('docs/art/' + file + '.csv', 'utf8')
    .trim()
    .split(/\r?\n/)
  const keys = header.split(',')
  return lines.map((line) => {
    const values = line.split(',')
    assert.equal(values.length, keys.length, line)
    return Object.fromEntries(keys.map((key, i) => [key, values[i]]))
  })
}
export async function check(root) {
  const inventory = rows('core'),
    samples = rows('register').filter((s) => s.试装轮次 === '27'),
    batches = rows('batches')
  const design = readFileSync('docs/seven-system-design.md', 'utf8')
  const generic = batches.filter((b) => b.阶段 === '通用')
  assert.equal(batches.length, 85)
  assert.equal(inventory.length, 624)
  assert.equal(samples.length, 15)
  for (const key of ['名称', '资源键'])
    assert.equal(new Set(inventory.map((i) => i[key])).size, 624, key)
  for (const b of generic) {
    const group = inventory.filter((i) => i.批次 === b.批次)
    assert.equal(group.length, +b.暂估项数, b.批次)
    for (const item of group) {
      assert.equal(item.交付轮次, b.交付轮次)
      assert.equal(item.来源方式, b.来源方式)
      assert.match(item.资源键, /^art\.core:[a-z][a-z0-9_]*$/)
      assert.ok(item.用途 && design.includes('### ' + item.设计条目 + ' ·'), item.资源键)
    }
  }
  assert.deepEqual(
    ['自制', '加工', '直用'].map((t) => inventory.filter((i) => i.来源方式 === t).length),
    [552, 64, 8],
  )
  assert.deepEqual(
    [28, 29, 30, 31, 32, 33, 34, 35].map((r) => inventory.filter((i) => +i.交付轮次 === r).length),
    [12, 108, 96, 88, 116, 64, 88, 52],
  )
  const assets = {},
    catalog = json(pack + '/resources.json')
  const entries = Object.entries({ ...catalog.images, ...catalog.icons })
  assert.equal(entries.length, 20)
  const expected = new Set(samples.map((s) => s.资源键))
  assert.equal(expected.size, 15)
  for (const id of Object.values(layout.states)) expected.add('art.core:' + id)
  assert.deepEqual(new Set(entries.map(([k]) => k)), expected)
  const files = [
    'manifest.toml',
    'resources.json',
    ...Object.values(catalog.locales),
    ...entries.map(([, file]) => file),
  ]
  const bytes = files.reduce((total, file) => total + statSync(pack + '/' + file).size, 0)
  let rgba = 0
  for (const [key, file] of entries) {
    const src = await loadImage(pack + '/' + file)
    assets[key.split(':')[1]] = src
    rgba += src.width * src.height * 4
    for (const scene of ['channel', 'isles']) {
      const ui = json(root + '/' + scene + '/zh-CN.json')
      assert.deepEqual(ui.icons[key] || ui.images[key], [src.width, src.height], key)
      assert.deepEqual(
        new Set(Object.keys(json(root + '/' + scene + '/summary.json').appearance[0].files)),
        new Set(files),
      )
    }
  }
  assert.ok(files.length <= 512 && bytes <= 32 * 1024 ** 2 && rgba <= 64 * 1024 ** 2)
  for (const sample of samples) {
    const item = inventory.find((i) => i.资源键 === sample.资源键)
    for (const key of ['批次', '交付轮次', '来源方式', '名称']) assert.equal(item[key], sample[key])
    assert.equal(
      sample.成品路径,
      pack + '/' + (catalog.icons[item.资源键] || catalog.images[item.资源键]),
    )
    assert.equal(sha(sample.成品路径), sample.SHA256)
    assert.ok(statSync(sample.母版路径).size > 0)
  }
  assert.equal(
    new Set(Object.values(layout.states).map((id) => sha(pack + '/' + id + '.png'))).size,
    6,
  )
  const scenes = {}
  for (const scene of ['channel', 'isles']) {
    const ui = json(root + '/' + scene + '/en-GB.json')
    const panel = Object.values(ui.panels)[0]
    assert.ok(panel.inbox)
    assert.equal(panel.image, scene === 'channel' ? 'art.core:grain_depot' : null)
    const overlay = json(root + '/' + scene + '/summary.json').appearance[1]
    assert.equal(overlay.id, 'art.' + scene)
    const extra = Object.keys(overlay.files)
    const total = bytes + extra.reduce((n, f) => n + statSync(art + '/' + scene + '/' + f).size, 0)
    assert.ok(extra.length <= 512 && total <= 32 * 1024 ** 2)
    scenes[scene] = { files: files.length + extra.length, bytes: total, rgba }
  }
  const stats = {
    batches: generic.length,
    items: inventory.length,
    samples: samples.length,
    png: entries.length,
    files: files.length,
    bytes,
    rgba,
    scenes,
  }
  console.log(stats)
  return { assets, stats }
}
