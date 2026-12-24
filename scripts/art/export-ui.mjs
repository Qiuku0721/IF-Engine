// Output a standalone add-on to the 0.28.0 art.core pack. Lower densities
// are optional review exports, never enabled alongside the production set.
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { rows, sha } from './check.mjs'
import { items } from './components.mjs'
import { component } from './control-layers.mjs'
import { finish, metalSource } from './finishes.mjs'
import { surface } from './metal.mjs'

const [, , root, scales] = process.argv
assert.ok(root, 'pass a new export directory')
mkdirSync(root)
const dir = root + '/art.ui'
mkdirSync(dir)
if (scales) {
  mkdirSync(scales)
  for (const s of [1, 1.5]) mkdirSync(scales + '/' + s)
}
const save = (file, data) => writeFileSync(root + '/' + file, JSON.stringify(data, null, 2) + '\n')
const inventory = rows('core').filter((row) => row.交付轮次 === '29')
assert.equal(inventory.length, 108)
assert.deepEqual(
  Object.keys(items),
  inventory.map((r) => r.资源键.split(':')[1]),
)
const images = {},
  hashes = new Map(),
  source = await metalSource()
for (const row of inventory) {
  const id = row.资源键.split(':')[1]
  const {
    size: [w, h],
    states,
  } = items[id]
  for (const [state, key] of Object.entries(states)) {
    const canvas = row.来源方式 === '加工' ? finish(id, w, h, source) : component(id, w, h, state)
    assert.equal(canvas.width, 2 * w)
    assert.equal(canvas.height, 2 * h)
    const file = key + '.png'
    writeFileSync(dir + '/' + file, canvas.toBuffer('image/png'))
    const hash = sha(dir + '/' + file)
    assert.ok(!hashes.has(hash), key + ' duplicate of ' + hashes.get(hash))
    hashes.set(hash, key)
    images['art.core:' + key] = file
    if (scales)
      for (const scale of [1, 1.5]) {
        const c = surface(w, h, scale)
        c.drawImage(canvas, 0, 0, w, h)
        writeFileSync(scales + '/' + scale + '/' + file, c.canvas.toBuffer('image/png'))
      }
  }
}
writeFileSync(
  dir + '/manifest.toml',
  [
    'format = 3',
    'id = "art.ui"',
    'version = "0.29.0"',
    'api_version = 1',
    'depends = ["art.core@=0.28.0"]',
    'resources = "resources.json"',
    '',
  ].join('\n'),
)
save('art.ui/resources.json', { images })
save('layout.json', { version: '0.29.0', density: 2, namespace: 'art.core', items })
console.log(inventory.length, 'items', hashes.size, 'unique state PNGs')
