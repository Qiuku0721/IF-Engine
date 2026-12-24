// Build into a fresh directory. The lower density exports stay outside the runtime pack.
import { mkdirSync, writeFileSync, copyFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { rows, art, json, sha } from './check.mjs'
import { surface } from './metal.mjs'
import { action, outlines, source } from './action-layers.mjs'

const [, , root, scales] = process.argv
assert.ok(root, 'pass a new export directory')
const pack = root + '/art.actions'
mkdirSync(root)
mkdirSync(pack)
if (scales) {
  mkdirSync(scales)
  for (const density of [1, 1.5]) mkdirSync(scales + '/' + density)
}
const icons = {},
  items = {}
const labels = {
  'A04-1':
    'Pause|Resume|Slow|Medium|Fast|Next hour|Next day|Calendar|Go to capital|Centre selection|Pan|Reset view|Layers|Terrain|Political|Operations|Transport|Resources|Population|Fog of war',
  'A04-2':
    'Profiles|New profile|Copy profile|Apply profile|Scenario|Country|New game|Continue|Save|Load|Autosave|Save as|Back up|Restore|Mods|Enable mod|Disable mod|Dependencies|Conflict|Missing content|Version|Version mismatch|Content lock|Offline snapshot',
  'A04-4':
    'Urgent alert|Notification|Inbox|Command log|Accepted|Rejected|Queued|Resolved|Timed out|Due soon|Shortage|Deficit|Damage|Route cut|Enemy nearby|Victory|Defeat|Weekly report|Acknowledge|Remind later',
  'A04-7':
    'Search|Zoom in|Zoom out|Close|Confirm|Add|Remove|Back|Forward|Move up|Move down|First|Last|Edit|Delete|Copy|Paste|Undo|Redo|Refresh|Filter|Sort|More|Information|Help|Pin|Unpin|Show|Hide|Maximise|Minimise|External link',
}
const inventory = rows('core').filter((r) => r.交付轮次 === '30')
assert.equal(inventory.length, 96)
for (const [batch, titles] of Object.entries(labels)) {
  const group = inventory.filter((r) => r.批次 === batch)
  const english = titles.split('|')
  assert.equal(group.length, english.length)
  for (const [i, row] of group.entries()) {
    const id = row.资源键.split(':')[1],
      file = id + '.png'
    assert.equal(!!outlines[id], row.来源方式 === '加工', id)
    const target = pack + '/' + file
    if (id === 'zoom_in') copyFileSync(art + '/art.core/' + file, target)
    else writeFileSync(target, action(id).toBuffer('image/png'))
    icons[row.资源键] = file
    const item = (items[id] = { batch, usage: row.用途, 'zh-CN': row.名称, 'en-GB': english[i] })
    if (outlines[id]) {
      const base = source(id)
      item.outline = {
        url: 'https://github.com/lucide-icons/lucide/blob/0.468.0/icons/' + outlines[id] + '.svg',
        path: base + '.svg',
        sha256: sha(base + '.svg'),
        contributors: json(base + '.json').contributors,
      }
      assert.ok(item.outline.contributors.length)
    }
    if (scales) {
      const bitmap = await loadImage(target)
      for (const density of [1, 1.5]) {
        const c = surface(40, 40, density)
        c.drawImage(bitmap, 0, 0, 40, 40)
        writeFileSync(scales + '/' + density + '/' + file, c.canvas.toBuffer('image/png'))
      }
    }
  }
}
for (const f of ['Lucide-LICENSE.txt', 'Feather-LICENSE.txt'])
  copyFileSync(art + '/sources/' + f, pack + '/' + f)
writeFileSync(
  pack + '/manifest.toml',
  [
    'format = 3',
    'id = "art.actions"',
    'version = "0.30.0"',
    'api_version = 1',
    'depends = ["art.core@=0.28.0"]',
    'resources = "resources.json"',
    '',
  ].join('\n'),
)
writeFileSync(pack + '/resources.json', JSON.stringify({ icons }, null, 2) + '\n')
writeFileSync(
  root + '/layout.json',
  JSON.stringify(
    { version: '0.30.0', namespace: 'art.core', size: [40, 40], density: 2, items },
    null,
    2,
  ) + '\n',
)
console.log(Object.keys(icons).length, 'icons,', Object.keys(outlines).length, 'Lucide outlines')
