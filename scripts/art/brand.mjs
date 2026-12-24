// Rebuild the production packs. One scene per selection, with the same art.core.
import { mkdirSync, writeFileSync, copyFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import opentype from 'opentype.js'
import { art, layout, json, rows, sha } from './check.mjs'
import { surface, paint, crest } from './metal.mjs'

const root = process.argv[2]
assert.ok(root, 'pass a new export directory')
mkdirSync(root)
const font = opentype.loadSync(art + '/' + layout.font)
const spec = json('art/round28/layout.json')
const catalog = (id, file) => ({ ['art.core:' + id]: file })
const core = root + '/art.core'
function manifest(dir, id, resources, depends = []) {
  mkdirSync(dir)
  const body = [
    'format = 3',
    'id = "' + id + '"',
    'version = "0.28.0"',
    'api_version = 1',
    'depends = ' + JSON.stringify(depends),
    'resources = "resources.json"',
    '',
  ]
  writeFileSync(dir + '/manifest.toml', body.join('\n'))
  writeFileSync(dir + '/resources.json', JSON.stringify(resources, null, 2) + '\n')
}

// Editable serif outlines. The Chinese line describes the engine, never renames it.
function wordmark(zh) {
  const c = surface(960, 300)
  function type(text, y, width, tracking, height) {
    for (const ch of text) assert.ok(font.charToGlyphIndex(ch), ch)
    const path = font.getPath(text, 0, 0, 200, { tracking })
    const { x1, x2, y1, y2 } = path.getBoundingBox()
    const scale = Math.min(width / (x2 - x1), height / (y2 - y1))
    const g = c.createLinearGradient(0, y1, 0, y2)
    for (const [at, color] of [
      [0, '#fbe6b2'],
      [0.24, '#fff9df'],
      [0.56, '#e8c080'],
      [0.74, '#ba7f44'],
      [0.92, '#ffdc8f'],
      [1, '#ce9550'],
    ])
      g.addColorStop(at, color)
    c.save()
    c.translate(480 - ((x1 + x2) * scale) / 2, y - y1 * scale)
    c.scale(scale, scale)
    const d = path.toPathData(3)
    c.save()
    c.translate(0, 5 / scale)
    paint(c, d, '#6b3c1b', '#160e09', 4 / scale)
    c.restore()
    paint(c, d, g, '#ffe4ab', 1.25 / scale)
    c.restore()
  }
  type(spec.engine, zh ? 14 : 32, 910, zh ? 35 : 6, zh ? 181 : 206)
  if (zh) type(spec.descriptor, 219, 520, 465, 60)
  const y = zh ? 250 : 262
  for (const side of [-1, 1]) {
    c.save()
    c.translate(480, y)
    c.scale(side, 1)
    const end = zh ? 305 : 38
    paint(c, 'M' + end + ' -2 L450 0 L' + end + ' 2Z', '#dbaf70')
    paint(c, 'M' + (end - 20) + ' 0 l9 -6 9 6 -9 6Z', '#ffe0a0')
    c.restore()
  }
  if (!zh)
    paint(c, 'M480 241 L485 257 L502 262 L485 267 L480 283 L475 267 L458 262 L475 257Z', '#f5cc87')
  return c.canvas
}

const marks = { wordmark_zh: wordmark(true), wordmark_en: wordmark(false) }
manifest(core, 'art.core', {
  icons: catalog('crest', 'crest.png'),
  images: {
    ...catalog('wordmark_zh', 'wordmark_zh.png'),
    ...catalog('wordmark_en', 'wordmark_en.png'),
  },
})
const badge = surface(256, 256)
badge.drawImage(crest(), 0, 0, 256, 256)
for (const [key, canvas] of Object.entries({ crest: badge.canvas, ...marks }))
  writeFileSync(core + '/' + key + '.png', canvas.toBuffer('image/png'))
assert.equal(sha(core + '/crest.png'), sha(art + '/art.core/crest.png'))

const keys = rows('core')
  .filter((r) => r.交付轮次 === '28')
  .map((r) => r.资源键.split(':')[1])
assert.deepEqual(keys, ['crest', ...Object.keys(marks), ...Object.keys(spec.scenes)])
for (const id of Object.keys(spec.scenes)) {
  const file = id + '.png'
  const src = await loadImage((id === 'menu_scene' ? art : 'art/round28') + '/masters/' + file)
  const target = root + '/' + id
  manifest(target, 'art.scene.' + id, { images: catalog(id, file) }, ['art.core@=0.28.0'])
  const c = surface(1920, 1080)
  const scale = Math.max(1920 / src.width, 1080 / src.height)
  const w = src.width * scale,
    h = src.height * scale
  c.drawImage(src, (1920 - w) / 2, (1080 - h) / 2, w, h)
  writeFileSync(target + '/' + file, c.canvas.toBuffer('image/png'))
  console.log(id, src.width, src.height, sha(target + '/' + file))
}

// Optional test fixtures are never part of the production directory.
const fixture = process.argv[3]
if (fixture) {
  mkdirSync(fixture)
  const trial = json(art + '/art.core/resources.json')
  delete trial.icons['art.core:crest']
  delete trial.images['art.core:menu_scene']
  if (process.argv[5] === '--military') {
    delete trial.images['art.core:truck']
    delete trial.images['art.core:infantry']
    // The trial vehicle panel references an optional equipment sheet.
    delete trial.panels['art.core:vehicle']
  }
  if (['--military','--development'].includes(process.argv[5])) {
    delete trial.icons['art.core:industrial_methods']
    delete trial.icons['art.core:coordination']
  }
  if (['--military','--development','--economy'].includes(process.argv[5])) {
    delete trial.icons['art.core:grain_crate']
    delete trial.icons['art.core:mill']
  }
  if (process.argv[4] === '--actions') delete trial.icons['art.core:zoom_in']
  if (['--ui', '--actions'].includes(process.argv[4])) {
    const ui = json('art/round29/art.ui/resources.json')
    for (const key of Object.keys(ui.images)) delete trial.images[key]
  }
  manifest(fixture + '/trial', 'art.trial', trial, ['art.core@=0.28.0'])
  for (const f of [
    ...Object.values(trial.locales),
    ...Object.values(trial.images),
    ...Object.values(trial.icons),
    'Feather-LICENSE.txt',
    'Lucide-LICENSE.txt',
  ])
    copyFileSync(art + '/art.core/' + f, fixture + '/trial/' + f)
  for (const [name, scenario] of [
    ['channel', 'official.channel'],
    ['isles', 'ember.isles'],
  ]) {
    const ui = json(art + '/' + name + '/resources.json')
    manifest(fixture + '/' + name, 'art.' + name, ui, ['art.trial@=0.28.0', scenario + '@=1.0.0'])
    for (const f of Object.values(ui.locales))
      copyFileSync(art + '/' + name + '/' + f, fixture + '/' + name + '/' + f)
  }
}
