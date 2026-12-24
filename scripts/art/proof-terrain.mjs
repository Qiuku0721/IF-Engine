import { drawMap } from './map-scene.mjs'
import { GlobalFonts, loadImage } from '@napi-rs/canvas'
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { json, sha, layout } from './check.mjs'
import { surface } from './metal.mjs'
import { drawComponent } from './slices.mjs'

const root = process.argv[2],
  out = root + '/proofs/',
  base = 'art/round35/'
mkdirSync(out, { recursive: true })
assert.ok(GlobalFonts.registerFromPath('art/round27/' + layout.font, 'HanProof'))
const { items } = json(base + 'layout.json'),
  spec = json('art/round29/layout.json').items
const a = {},
  frames = {},
  seams = {}
for (const [id, v] of Object.entries(items)) {
  const src = (a[id] = await loadImage(base + v.path))
  assert.equal(sha(base + v.path), v.sha256)
  if (v.mode === 'repeat') {
    const c = surface(256, 256)
    c.drawImage(src, 0, 0)
    const p = c.getImageData(0, 0, 256, 256).data
    for (const stride of [4, 1024]) {
      let edge = 0,
        inner = 0
      for (let y = 0; y < 256; y++)
        for (let x = 0; x < 256; x++)
          for (let k = 0; k < 3; k++) {
            const i = (256 * y + x) * 4 + k
            if ((stride === 4 ? x : y) === 0) edge += Math.abs(p[i] - p[i + 255 * stride])
            else inner += Math.abs(p[i] - p[i - stride])
          }
      const ratio = (edge * 255) / inner
      seams[id + '-' + stride] = ratio
      assert.ok(ratio < 2, id + ' seam ' + ratio)
    }
  }
}
for (const key of [
  'resource_bar',
  'agenda_frame',
  'action_button',
  'action_button_selected',
  'place_label',
  'image_frame',
])
  a[key] = await loadImage('art/round29/art.ui/' + key + '.png')
let c
function nine(key, ...args) {
  drawComponent(c, a[key], spec[key.replace('_selected', '')], ...args)
}
function label(text, x, y, w, size, color = '#fff1ce', limit = 1) {
  assert.ok(text)
  c.fillStyle = color
  c.textBaseline = 'middle'
  c.textAlign = 'center'
  c.font = size + 'px HanProof'
  const lines = ['']
  for (const token of text.match(/[A-Za-z0-9]+\s*|./gu)) {
    if (c.measureText(lines.at(-1) + token).width > w) lines.push('')
    lines[lines.length - 1] += token
  }
  assert.ok(lines.length <= limit, text)
  lines.forEach((t, i) => c.fillText(t, x, y + (i - (lines.length - 1) / 2) * (size + 5)))
}
function save(id) {
  const file = out + id + '.png'
  writeFileSync(file, c.canvas.toBuffer('image/png'))
  frames[id] = sha(file)
}
function stamp(key, x, y, w, h = w) {
  c.drawImage(a[key], x - w / 2, y - h / 2, w, h)
}
for (const lang of ['zh', 'en'])
  for (const scale of [1, 1.5, 2]) {
    const en = lang === 'en',
      tag = en ? 'en-GB' : 'zh-CN',
      suffix = '-' + tag + '-' + 720 * scale
    for (const [id, start, count, cols] of [
      ['A10a', 0, 20, 5],
      ['A10b', 20, 20, 5],
      ['A13', 40, 12, 3],
    ]) {
      c = surface(1280, 720, scale)
      c.fillStyle = '#14212c'
      c.fillRect(0, 0, 1280, 720)
      Object.entries(items)
        .slice(start, start + count)
        .forEach(([key, v], i) => {
          const x = (((i % cols) + 0.5) * 1280) / cols,
            y = 180 * Math.floor(i / cols) + 76,
            w = cols === 3 ? 326 : 136
          stamp(key, x, y, w, (w * v.h) / v.w)
          label(v[lang], x, y + 85, 236, 17)
        })
      save(id + suffix)
    }
    for (const name of ['channel', 'isles']) {
      const sea = name === 'isles',
        dir = root + '/' + name + '/',
        p = json(dir + 'preview/report.json').preview
      const { texts, panels } = json(dir + tag + '.json'),
        event = sea ? 'water_supply' : 'grain_depot'
      assert.equal(panels['art.core:agenda_' + name].image, 'art.core:' + event)
      for (const [zoom, z] of [
        ['far', 0.68],
        ['mid', 1],
        ['near', 1.78],
      ]) {
        c = surface(1280, 720, scale)
        drawMap(c, a, stamp, sea, z)
        nine('resource_bar', -4, -4, 1288, 64)
        label(sea ? (en ? 'Ember Isles' : '余烬群岛') : en ? 'North Sea' : '北海', 135, 25, 240, 24)
        label(en ? 'Supply network' : '补给网络', 640, 25, 350, 20, '#ebbf77')
        label(Math.round(z * 100) + '%', 1180, 25, 152, 20)
        const left = 835 + Math.ceil(55 * z) + 8
        nine('place_label', left, 333, 176, 48)
        label(sea ? (en ? 'Mist Harbor' : '雾港') : en ? 'Lille' : '里尔', left + 88, 356, 159, 21)
        nine('agenda_frame', 38, 108, 404, 511)
        label(en ? texts[p.event] : p.title, 240, 174, 356, 23, '#ffdf9a', 2)
        stamp(event, 240, 295, 360, 150)
        nine('image_frame', 54, 215, 372, 160)
        p.branches.forEach(({ option }, i) => {
          nine(i ? 'action_button' : 'action_button_selected', 60, 397 + i * 99, 360, 88)
          label(en ? texts[option.key] : option.title, 240, 440 + i * 99, 316, 17, '#fff1ce', 3)
        })
        save(name + '-' + zoom + suffix)
      }
    }
  }
assert.equal(Object.keys(frames).length, 54)
writeFileSync(
  out + 'report.json',
  JSON.stringify({ frames, seams, groups: json(root + '/capacity.json') }, null, 2) + '\n',
)
