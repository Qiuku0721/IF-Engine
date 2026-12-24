import { rows, sha, json } from './check.mjs'
import { execFileSync } from 'node:child_process'
import { statSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import assert from 'node:assert/strict'

const root = process.argv[2]
mkdirSync(root, { recursive: true })
const accepted = rows('register').filter((r) => r.状态 === '已验收')
const batches = rows('batches').filter((r) => r.阶段 === '通用')
const core = rows('core')
assert.equal(batches.length, 59)
for (const list of [accepted, core]) {
  assert.equal(list.length, 624)
  assert.equal(new Set(list.map((r) => r.资源键)).size, 624)
}
for (const [source, count] of Object.entries({ 自制: 552, 加工: 64, 直用: 8 }))
  assert.equal(accepted.filter((r) => r.来源方式 === source).length, count)
for (const b of batches) {
  assert.equal(b.状态, '已验收')
  assert.equal(b.暂估项数, b.已验收)
  assert.equal(accepted.filter((r) => r.批次 === b.批次).length, +b.已验收)
}
const files = new Set()
for (let i = 28; i <= 35; i++) {
  for (const line of readFileSync('art/round' + i + '/files.sha256', 'utf8')
    .trim()
    .split(/\r?\n/)) {
    const [hash, path] = line.split('  ')
    assert.equal(sha(path), hash.toLowerCase(), path)
    files.add(path)
  }
}
assert.equal(files.size, 1078)
const paths = {}
const catalogs = {}
for (const r of accepted) {
  assert.ok(batches.some((b) => b.批次 === r.批次 && b.交付轮次 === r.交付轮次 && b.来源方式 === r.来源方式))
  const item = core.find((i) => i.资源键 === r.资源键)
  for (const k of ['批次', '交付轮次', '名称', '来源方式']) assert.equal(item[k], r[k], r.资源键)
  for (const v of Object.values(r)) assert.ok(v.trim(), r.资源键)
  for (const path of [r.母版路径, r.许可及证据, r.验收证据]) assert.ok(statSync(path).size, path)
  assert.ok(files.has(r.成品路径), r.成品路径)
  assert.equal(sha(r.成品路径), r.SHA256.toLowerCase(), r.资源键)
  paths[r.归属包] = r.成品路径.slice(0, r.成品路径.lastIndexOf('/'))
}
for (const [pack, path] of Object.entries(paths)) {
  const { images, icons } = json(path + '/resources.json')
  catalogs[pack] = { ...images, ...icons }
}
for (const r of accepted)
  assert.equal(paths[r.归属包] + '/' + catalogs[r.归属包][r.资源键], r.成品路径)
const states = Object.values(json('art/round29/layout.json').items).flatMap((v) => Object.values(v.states))
assert.equal(new Set(states).size, 370)
console.log('624 keys verified', files.size, 'hashed files')
const run = (...args) =>
  JSON.parse(execFileSync('target/release/game-cli.exe', args, { encoding: 'utf8', windowsHide: true }))
const groups = {},
  seen = new Set()
const common = ['core', 'ui', 'actions', 'systems', 'economy', 'development', 'military']
for (const [name, entry] of Object.entries({
  base: 'packs/base',
  channel: 'packs/sample.northsea/channel.toml',
  isles: 'packs/ember.isles',
})) {
  const plain = run('content-info', entry)
  function group(id, ...extra) {
    const dirs = [...common, ...extra].map((p) => paths['art.' + p] ?? 'art/round35/art.' + p)
    const args = [entry, ...dirs]
    const info = run('content-info', ...args)
    assert.equal(info.lock, plain.lock)
    assert.deepEqual(info.scenario, plain.scenario)
    assert.equal(info.appearance.length, dirs.length)
    let bytes = 0
    for (const p of info.appearance) {
      assert.ok(Object.keys(p.files).length <= 512)
      const dir = paths[p.id] ?? 'art/round35/' + p.id
      for (const f in p.files) bytes += statSync(dir + '/' + f).size
    }
    const ui = run('ui-info', 'zh-CN', ...args)
    const en = run('ui-info', 'en-GB', ...args)
    for (const k of ['images', 'icons']) assert.deepEqual(ui[k], en[k])
    const assets = { ...ui.images, ...ui.icons }
    for (const state of states) assert.ok(assets['art.core:' + state], state)
    const rgba = Object.values(assets).reduce((sum, [w, h]) => sum + w * h * 4, 0)
    assert.ok(bytes <= 32 * 1024 ** 2 && rgba <= 64 * 1024 ** 2)
    for (const r of accepted)
      if (dirs.includes(paths[r.归属包])) {
        assert.ok(assets[r.资源键], r.资源键)
        seen.add(r.资源键)
      }
    groups[name + '-' + id] = {
      entry,
      dirs,
      bytes,
      rgba,
      free: 64 * 1024 ** 2 - rgba,
      assets: Object.keys(assets),
    }
  }
  for (const p in paths) if (p.startsWith('art.scene.')) group(p.slice(10), p.slice(4))
  for (const p of ['arms', 'vehicles', 'ships', 'aircraft']) group(p, 'scene.loading_factory', p)
  for (const p of ['civic', 'industry', 'reports'])
    group(p, 'terrain', 'events', 'agenda', p, ...(name === 'base' ? [] : [name]))
  console.log(name, 'passed')
}
assert.equal(seen.size, 624)
assert.equal(Object.keys(groups).length, 48)
writeFileSync(root + '/groups.json', JSON.stringify(groups))
