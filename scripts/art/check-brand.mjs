import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { readdirSync, statSync, writeFileSync, mkdirSync } from 'node:fs'
import { json, rows, sha } from './check.mjs'

const root = process.argv[2]
const military = process.argv[3] === '--military'
const militaryItems = military && json('art/round34/layout.json').items
const development = military || process.argv[3] === '--development'
const economy = development || process.argv[3] === '--economy'
const systems = economy || process.argv[3] === '--systems'
const actions = systems || process.argv[3] === '--actions'
const components = actions || process.argv[3] === '--ui'
const actionPack = 'art/round30/art.actions'
const actionKeys = actions ? Object.keys(json(actionPack + '/resources.json').icons) : []
const devPack = 'art/round33/art.development'
const devKeys = development ? Object.keys(json(devPack + '/resources.json').icons) : []
const economyPack = 'art/round32/art.economy'
const economyKeys = economy ? Object.keys(json(economyPack + '/resources.json').icons) : []
const systemPack = 'art/round31/art.systems'
const systemKeys = systems ? Object.keys(json(systemPack + '/resources.json').icons) : []
const uiPack = 'art/round29/art.ui'
const uiKeys = components ? Object.keys(json(uiPack + '/resources.json').images) : []
const shipped = 'art/round28/packs',
  trial = root + '/fixtures'
const spec = json('art/round28/layout.json')
const scenes = Object.keys(spec.scenes)
const core = shipped + '/art.core'
const cli = 'target/release/game-cli.exe'
const run = (...args) => execFileSync(cli, args, { encoding: 'utf8', windowsHide: true }).trim()
const report = { engine: spec.engine, version: '0.28.0', groups: [], rejected: {} }
if (components) report.components = '0.29.0'
if (development) {
  report.development = '0.33.0'
  assert.equal(devKeys.length, 64)
}
if (economy) {
  report.economy = '0.32.0'
  assert.equal(economyKeys.length, 116)
  const samples = json(trial + '/trial/resources.json')
  assert.equal(Object.keys(samples.images).length + Object.keys(samples.icons).length, military ? 2 : development ? 4 : 6)
  for (const key of [...economyKeys,...devKeys]) assert.equal(samples.icons[key], undefined)
}
if (systems) {
  report.systems = '0.31.0'
  assert.equal(systemKeys.length, 88)
}
if (actions) {
  report.actions = '0.30.0'
  assert.equal(actionKeys.length, 96)
  assert.equal(json(trial + '/trial/resources.json').icons['art.core:zoom_in'], undefined)
}
const files = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => (f.parentPath + '/' + f.name).replaceAll('\\', '/').slice(dir.length + 1))
    .sort()
const rebuilt = root.replaceAll('\\', '/') + '/brand'
assert.deepEqual(files(rebuilt), files(shipped))
for (const f of files(shipped)) assert.equal(sha(shipped + '/' + f), sha(rebuilt + '/' + f), f)
const inventory = rows('core').filter((r) => r.交付轮次 === '28')
const accepted = rows('register').filter((r) => r.状态 === '已验收')
assert.equal(inventory.length, 12)
assert.equal(new Set(accepted.map((s) => s.资源键)).size, accepted.length)
for (const batch of rows('batches')) {
  const count = accepted.filter((s) => s.批次 === batch.批次).length
  assert.equal(+batch.已验收, count, batch.批次)
  if (batch.交付轮次 === '28') assert.equal(count, +batch.暂估项数)
}
assert.equal(new Set(accepted.filter((s) => s.交付轮次 === '28').map((s) => s.SHA256)).size, 12)
for (const item of inventory) {
  const record = accepted.find((s) => s.资源键 === item.资源键)
  for (const k of ['名称', '来源方式', '批次', '交付轮次']) assert.equal(record[k], item[k])
  const id = item.资源键.split(':')[1]
  const dir = scenes.includes(id) ? shipped + '/' + id : core
  assert.equal(record.成品路径, dir + '/' + id + '.png')
  assert.equal(sha(record.成品路径), record.SHA256)
  for (const k of ['母版路径', '来源网址或记录', '许可及证据', '验收证据'])
    assert.ok(statSync(record[k]).size)
}
mkdirSync(root + '/groups')
for (const [name, entry] of [
  ['channel', 'packs/sample.northsea/channel.toml'],
  ['isles', 'packs/ember.isles'],
]) {
  const base = JSON.parse(run('content-info', entry))
  const sheets = military ? ['arms','vehicles','ships','aircraft'] : ['']
  for (const sheet of sheets) for (const scene of scenes) {
    const bundle = root + '/groups/' + name + '-' + scene + sheet
    const dirs = [core, shipped + '/' + scene, trial + '/trial', trial + '/' + name]
    if (components) dirs.push(uiPack)
    if (actions) dirs.push(actionPack)
    if (systems) dirs.push(systemPack)
    if (economy) dirs.push(economyPack)
    if (development) dirs.push(devPack)
    if (military) dirs.push('art/round34/art.military', 'art/round34/art.' + sheet)
    const args = [entry, ...dirs]
    const source = run('compile', bundle, ...args)
    const info = JSON.parse(source)
    assert.equal(info.scenario, base.scenario)
    assert.equal(info.lock, base.lock)
    assert.equal(run('content-info', bundle), source)
    const packPaths = new Map(
      dirs.map((dir, i) => [
        ['art.core', 'art.scene.' + scene, 'art.trial', 'art.' + name, 'art.ui', 'art.actions', 'art.systems', 'art.economy', 'art.development', 'art.military', 'art.' + sheet][i],
        dir,
      ]),
    )
    assert.deepEqual(new Set(info.appearance.map((p) => p.id)), new Set(packPaths.keys()))
    const stat = { ...(military ? { sheet } : {}), name, scene, files: 0, bytes: 0, rgba: 0 }
    for (const p of info.appearance) {
      const keys = Object.keys(p.files)
      assert.ok(keys.length <= 512)
      stat.files += keys.length
      for (const f of keys) stat.bytes += statSync(packPaths.get(p.id) + '/' + f).size
    }
    for (const tag of Object.keys(spec.wordmarks)) {
      const ui = run('ui-info', tag, bundle)
      assert.equal(run('ui-info', tag, ...args), ui)
      const { images, icons } = JSON.parse(ui)
      const assets = { ...images, ...icons }
      const count = (components ? 13 + uiKeys.length : 22) + (actions ? actionKeys.length - 1 : 0)
      assert.equal(Object.keys(assets).length, count + (military ? 68 : 0) + devKeys.length - (development ? 2 : 0) + systemKeys.length + economyKeys.length - (economy ? 2 : 0))
      for (const key of [...actionKeys, ...systemKeys, ...devKeys, ...economyKeys]) assert.deepEqual(icons[key], [80, 80], key)
      if (military) {
        for (const [id,item] of Object.entries(militaryItems)) {
          const key = 'art.core:' + id
          const active = item.pack === 'art.military' || item.pack === 'art.' + sheet
          assert.deepEqual(assets[key], active ? item.size.map(n => n*2) : undefined, key)
        }
      }
      for (const key of uiKeys) assert.ok(images[key], key)
      assert.deepEqual(icons['art.core:crest'], [256, 256])
      for (const key of Object.values(spec.wordmarks))
        assert.deepEqual(images['art.core:' + key], [960, 300])
      assert.deepEqual(images['art.core:' + scene], [1920, 1080])
      assert.deepEqual(
        scenes.filter((s) => assets['art.core:' + s]),
        [scene],
      )
      stat.rgba = Object.values(assets).reduce((n, [w, h]) => n + 4 * w * h, 0)
    }
    assert.ok(stat.bytes <= 32 * 1024 ** 2 && stat.rgba <= 64 * 1024 ** 2)
    report.groups.push(stat)
    console.log(name, scene, stat.files, 'files', stat.bytes, 'bytes', stat.rgba, 'decoded')
  }
}
// All eight menu/loading backgrounds fit alone but overflow with the shared layers.
const all = scenes.filter((k) => k !== 'key_visual').map((k) => shipped + '/' + k)
assert.equal(all.length, 8)
const rejected = spawnSync(
  cli,
  [
    'content-info',
    'packs/ember.isles',
    core,
    trial + '/trial',
    ...(components ? [uiPack] : []),
    ...(actions ? [actionPack] : []),
    ...(systems ? [systemPack] : []),
    ...(economy ? [economyPack] : []),
    ...(development ? [devPack] : []),
    ...(military ? ['art/round34/art.military','art/round34/art.vehicles'] : []),
    ...all,
  ],
  { encoding: 'utf8', windowsHide: true },
)
assert.notEqual(rejected.status, 0)
assert.match(
  rejected.stderr + rejected.stdout,
  /decoded image limit exceeded|resource input limit exceeded/,
)
report.rejected = {
  backgrounds: all.length,
  rgba: report.groups[0].rgba + 7 * 1920 * 1080 * 4,
  reason: (rejected.stderr + rejected.stdout).trim(),
}
console.log('overload correctly rejected', report.rejected)
writeFileSync(root + '/capacity.json', JSON.stringify(report, null, 2) + '\n')
