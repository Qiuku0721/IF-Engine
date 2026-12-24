import { execFileSync, spawnSync } from 'node:child_process'
import { statSync, writeFileSync, mkdirSync, readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { json, sha, rows } from './check.mjs'

const root = process.argv[2],
  cli = 'target/release/game-cli.exe'
const run = (...args) => execFileSync(cli, args, { encoding: 'utf8', windowsHide: true }).trim()
const groups = [],
  items = json('art/round35/layout.json').items
mkdirSync(root + '/groups', { recursive: true })
for (const [name, entry] of [
  ['channel', 'packs/sample.northsea/channel.toml'],
  ['isles', 'packs/ember.isles'],
]) {
  const plain = JSON.parse(run('content-info', entry))
  const paths = [
    '28/packs/art.core',
    '29/art.ui',
    '30/art.actions',
    '31/art.systems',
    '32/art.economy',
    '33/art.development',
    '34/art.military',
    '35/art.terrain',
    '35/art.events',
    '35/art.agenda',
    '35/art.' + name,
  ].map((p) => 'art/round' + p)
  for (const sheet of ['civic', 'industry', 'reports']) {
    const dirs = [...paths, 'art/round35/art.' + sheet],
      args = [entry, ...dirs]
    const bundle = root + '/groups/' + name + '-' + sheet
    const source = run('compile', bundle, ...args),
      info = JSON.parse(source)
    assert.equal(run('content-info', bundle), source)
    assert.equal(info.lock, plain.lock)
    assert.equal(info.scenario, plain.scenario)
    assert.equal(info.appearance.length, dirs.length)
    let files = 0,
      bytes = 0,
      rgba = 0
    for (const p of info.appearance) {
      const dir = dirs.find((d) => d.endsWith('/' + p.id))
      for (const file of Object.keys(p.files)) {
        bytes += statSync(dir + '/' + file).size
        files++
      }
    }
    for (const locale of ['zh-CN', 'en-GB']) {
      const ui = run('ui-info', locale, bundle)
      assert.equal(ui, run('ui-info', locale, ...args))
      const { images, icons } = JSON.parse(ui)
      for (const { key, w, h, path } of Object.values(items)) {
        assert.deepEqual(
          images[key],
          ['art.events', 'art.terrain', 'art.' + sheet].includes(path.split('/')[0]) ? [w, h] : undefined,
          key,
        )
      }
      rgba = Object.values({ ...images, ...icons }).reduce((n, [w, h]) => n + 4 * w * h, 0)
    }
    assert.ok(bytes <= 32 * 1024 ** 2 && rgba <= 64 * 1024 ** 2)
    groups.push({ name, sheet, files, bytes, rgba, free: 64 * 1024 ** 2 - rgba })
  }
  const rejected = spawnSync(
    cli,
    [
      'content-info',
      entry,
      ...paths,
      ...['civic', 'industry', 'reports'].map((k) => 'art/round35/art.' + k),
    ],
    { encoding: 'utf8', windowsHide: true },
  )
  assert.notEqual(rejected.status, 0)
  assert.match(rejected.stderr, /decoded image limit exceeded/)
}
console.table(groups)
writeFileSync(root + '/capacity.json', JSON.stringify(groups, null, 2) + '\n')
const accepted = rows('register').filter((r) => r.状态 === '已验收')
const inventory = rows('core').filter((r) => r.交付轮次 === '35')
assert.equal(inventory.length, 52)
assert.equal(new Set(accepted.map((r) => r.资源键)).size, accepted.length)
for (const row of inventory) {
  const v = items[row.资源键.split(':')[1]]
  const record = accepted.find((r) => r.资源键 === row.资源键)
  assert.equal(v.batch, row.批次)
  assert.equal(v.zh, row.名称)
  assert.equal(record.成品路径, 'art/round35/' + v.path)
  assert.equal(record.SHA256, sha(record.成品路径))
  assert.equal(record.SHA256, v.sha256)
}
for (const batch of rows('batches').filter((b) => b.交付轮次 === '35')) {
  const count = accepted.filter((r) => r.批次 === batch.批次).length
  assert.equal(count, +batch.已验收)
  assert.equal(count, +batch.暂估项数)
}
for (const line of readFileSync('art/round35/files.sha256', 'utf8').trim().split(/\r?\n/)) {
  const [digest, path] = line.split('  ')
  assert.equal(sha(path), digest, path)
}
