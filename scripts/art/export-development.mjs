// Write to a fresh directory. Keep scales and translated labels outside the pack.
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { rows } from './check.mjs'
import { surface } from './metal.mjs'
import { developmentIcon } from './development-layers.mjs'

const [, , root, scales] = process.argv
assert.ok(root, 'pass a new export directory')
const pack = root + '/art.development'
const icons = {}, items = {}
const inventory = rows('core').filter((r) => r.交付轮次 === '33')
assert.equal(inventory.length, 64)
mkdirSync(root)
mkdirSync(pack)
if (scales) {
  mkdirSync(scales)
  for (const scale of [1, 1.5]) mkdirSync(scales + '/' + scale)
}
for (const row of inventory) {
  assert.equal(row.来源方式, '自制')
  const id = row.资源键.split(':')[1], file = id + '.png'
  const { english, tier, bitmap } = developmentIcon(id, row.批次)
  icons[row.资源键] = file
  items[id] = {
    tier, batch: row.批次, usage: row.用途, design: row.设计条目,
    'zh-CN': row.名称, 'en-GB': english,
  }
  writeFileSync(pack + '/' + file, bitmap.toBuffer('image/png'))
  if (scales)
    for (const scale of [1, 1.5]) {
      const c = surface(40, 40, scale)
      c.drawImage(bitmap, 0, 0, 40, 40)
      writeFileSync(scales + '/' + scale + '/' + file, c.canvas.toBuffer('image/png'))
    }
}
writeFileSync(pack + '/manifest.toml', `format = 3
id = "art.development"
version = "0.33.0"
api_version = 1
depends = ["art.core@=0.28.0"]
resources = "resources.json"
`)
writeFileSync(pack + '/resources.json', JSON.stringify({ icons }, null, 2) + '\n')
const layout = {
  version: '0.33.0', namespace: 'art.core', size: [40, 40], density: 2,
  disabledOpacity: 0.46, items,
}
writeFileSync(root + '/layout.json', JSON.stringify(layout, null, 2) + '\n')
console.log(Object.keys(icons).length, 'original development icons')
