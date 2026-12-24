import { mkdirSync, readFileSync, writeFileSync, copyFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'
import { surface, masters, styles } from './metal.mjs'

const root = 'art/round27',
  pack = process.argv[2] || root + '/art.core'
const layout = JSON.parse(readFileSync(root + '/layout.json'))
const manifest =
  'format = 3\nid = "art.core"\nversion = "0.27.0"\napi_version = 1\nresources = "resources.json"\n'
const catalog = {
  locales: { zh: 'zh.json', en: 'en.json' },
  images: {},
  icons: {},
  panels: {
    'art.core:logistics': {
      title: 'art.core:title',
      icon: 'art.core:grain_crate',
      image: 'art.core:grain_depot',
    },
    'art.core:vehicle': {
      title: 'art.core:vehicle_title',
      icon: 'art.core:industrial_methods',
      image: 'art.core:truck',
    },
  },
}
const en = {
  'art.core:title': 'Grain transport',
  'art.core:vehicle_title': 'Motor transport',
  'ui:inbox': 'Agenda',
  'ui:language': 'Language',
  'ui:panels': 'Panel',
  'ui:empty': 'No pending items',
}
const zh = { 'art.core:title': '粮运图鉴', 'art.core:vehicle_title': '通用运输车辆' }
const sizes = {
  crest: [256, 256],
  menu_scene: [1920, 1080],
  agenda_frame: [256, 256],
  flag_frame: [144, 96],
  infantry: [160, 80],
  person_silhouette: [240, 300],
  truck: [576, 240],
  grain_depot: [576, 240],
  farmland: [512, 512],
}
const inputs = await masters()
mkdirSync(pack, { recursive: true })
const save = (name, data) => writeFileSync(pack + '/' + name, data)
for (const [id, src] of Object.entries(inputs)) {
  const button = id.startsWith('action_button')
  const [w, h] = button ? [224, 88] : sizes[id] || [80, 80]
  const c = surface(w, h)
  if (id === 'truck') {
    const scale = Math.min((w - 14) / src.width, (h - 10) / src.height)
    c.drawImage(
      src,
      (w - src.width * scale) / 2,
      (h - src.height * scale) / 2,
      src.width * scale,
      src.height * scale,
    )
  } else c.drawImage(src, 0, 0, w, h)
  const file = id + '.png'
  save(file, c.canvas.toBuffer('image/png'))
  const table = w === 80 || id === 'crest' ? catalog.icons : catalog.images
  table['art.core:' + id] = file
}
assert.deepEqual(Object.keys(layout.states), styles)
for (const key of Object.values(layout.states)) assert.ok(catalog.images['art.core:' + key])
for (const key of Object.values(layout.bindings))
  assert.ok(catalog.images[key] || catalog.icons[key])
save('manifest.toml', manifest)
for (const [id, obj] of Object.entries({ resources: catalog, en, zh }))
  save(id + '.json', JSON.stringify(obj, null, 2) + '\n')
for (const f of ['Lucide-LICENSE.txt', 'Feather-LICENSE.txt'])
  copyFileSync(root + '/sources/' + f, pack + '/' + f)
console.log('Exported', Object.keys(inputs).length, 'PNGs to', pack)
for (const f of Object.values({ ...catalog.images, ...catalog.icons }))
  console.log(
    createHash('sha256')
      .update(readFileSync(pack + '/' + f))
      .digest('hex'),
    f,
  )
