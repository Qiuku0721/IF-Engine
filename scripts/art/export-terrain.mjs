import { createCanvas, loadImage } from '@napi-rs/canvas'
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { json, sha } from './check.mjs'

const base = 'art/round35',
  src = base + '/masters/',
  out = process.argv[2] || base
const sources = json(src + 'sources.json')
const raw = await Promise.all(
  sources.map((s) => {
    const path = src + s.id + '.jpg'
    assert.equal(sha(path), s.sha256)
    return loadImage(path)
  }),
)
const atlas = await Promise.all(['terrain', 'events1', 'events2'].map((id) => loadImage(src + id + '.png')))
const rows = readFileSync('docs/art/core.csv', 'utf8')
  .split(/\r?\n/)
  .map((s) => s.split(','))
  .filter((r) => r[1] === '35')
assert.equal(rows.length, 52)
const items = {},
  terrain = { images: {} },
  events = { images: {} },
  civic = { images: {} },
  industry = { images: {} },
  reports = { images: {} }
const save = (path, data) => writeFileSync(out + '/' + path, JSON.stringify(data, null, 2) + '\n')
function pack(id, data, deps = ['art.core@=0.28.0']) {
  mkdirSync(out + '/' + id, { recursive: true })
  writeFileSync(
    out + '/' + id + '/manifest.toml',
    'format = 3\nid = "' +
      id +
      '"\nversion = "0.35.0"\napi_version = 1\ndepends = ' +
      JSON.stringify(deps) +
      '\nresources = "resources.json"\n',
  )
  save(id + '/resources.json', data)
}
// Crossfade shifted copies near both wrap axes. The center remains untouched.
function wrap(c, n) {
  const im = c.getImageData(0, 0, n, n),
    p = im.data
  for (const step of [4, 4 * n]) {
    const copy = p.slice()
    for (let y = 0; y < n; y++)
      for (let x = 0; x < n; x++) {
        const t = step === 4 ? x : y,
          w = Math.max(0, 1 - Math.min(t, n - 1 - t) / 32)
        const i = 4 * (y * n + x),
          j = i + ((t < n / 2 ? 1 : -1) * step * n) / 2
        for (let k = 0; k < 3; k++) p[i + k] = copy[i + k] * (1 - w) + copy[j + k] * w
      }
  }
  c.putImageData(im, 0, 0)
}
function overlay(c, id) {
  let seed = 521
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  function line(y, width, color, dash = [], end = y) {
    c.strokeStyle = color
    c.lineWidth = width
    c.setLineDash(dash)
    c.beginPath()
    c.moveTo(0, y)
    c.lineTo(256, end)
    c.stroke()
  }
  function glow(x, y, r, color) {
    const g = c.createRadialGradient(x, y, 0, x, y, r)
    g.addColorStop(0, color)
    g.addColorStop(1, color.slice(0, 7) + '00')
    c.fillStyle = g
    c.fillRect(x - r, y - r, 2 * r, 2 * r)
  }
  if (id === 'lod') return glow(128, 128, 128, '#ffffffff')
  if (['cloud', 'mist', 'shadow'].includes(id)) {
    for (let i = 0; i < 140; i++) {
      const x = 52 + random() * 152,
        y = 86 + random() * 78
      glow(
        x,
        y,
        12 + random() * 39,
        id === 'shadow' ? '#08142124' : id === 'mist' ? '#b6d0de09' : y < 122 ? '#fff6df48' : '#afb4c234',
      )
    }
  } else if (id === 'wake') {
    for (let i = 0; i < 90; i++)
      line(32 + random() * 4, 1, '#deffff50', [], 32 + (i % 2 ? 1 : -1) * random() * 31)
  } else if (id === 'selection') {
    for (const [r, w, color] of [
      [103, 10, '#341f14'],
      [103, 5, '#ffc457'],
      [93, 2, '#fff7c9'],
    ]) {
      c.strokeStyle = color
      c.lineWidth = w
      c.beginPath()
      c.arc(128, 128, r, 0, Math.PI * 2)
      c.stroke()
    }
  } else if (id === 'rails') {
    line(32, 30, '#433930cf')
    line(32, 26, '#a38260', [5, 11])
    for (const y of [24, 40]) {
      line(y, 5, '#282825')
      line(y, 2, '#dfd8b8')
    }
  } else if (id === 'viaduct') {
    line(37, 46, '#15191da0', [10, 54])
    line(32, 34, '#c4ac88')
    line(32, 26, '#444849')
    line(32, 22, '#827866', [30, 2])
  } else {
    const [color, dash] = {
      road: ['#958369', []],
      frontier: ['#e6dad0', [24, 8]],
      supply_line: ['#ffc363', [12, 4]],
      front: ['#c74935', []],
    }[id]
    line(32, id === 'road' ? 26 : 12, '#211715ba')
    line(32, id === 'road' ? 20 : 6, color, dash)
    if (id === 'road') line(32, 1, '#dfd6af', [16, 16])
    if (id === 'front') line(25, 13, color, [6, 26])
  }
}
for (const [i, [batch, , key, zh, , , usage]] of rows.entries()) {
  const id = key.split(':')[1],
    event = i >= 40,
    packId =
      i >= 50
        ? 'art.reports'
        : i >= 46
          ? 'art.industry'
          : i >= 42
            ? 'art.civic'
            : event
              ? 'art.events'
              : 'art.terrain'
  const strip = i >= 28 && i < 36 && id !== 'selection'
  const [w, h] = event ? [576, 240] : [256, strip ? 64 : 256]
  const canvas = createCanvas(w, h),
    c = canvas.getContext('2d')
  c.imageSmoothingQuality = 'high'
  const tile = i < 8 || [8, 16, 17].includes(i)
  let master = 'scripts/art/export-terrain.mjs',
    detail
  if (i < 8) {
    master = src + sources[i].id + '.jpg'
    c.drawImage(raw[i], 0, 0, w, h)
  } else if (i < 28 || event) {
    const sheet = event ? (i < 46 ? 1 : 2) : 0,
      n = event ? (i - 40) % 6 : i - 8
    const cols = event ? 2 : 4,
      sw = atlas[sheet].width / cols,
      sh = atlas[sheet].height / (event ? 3 : 5)
    master = src + ['terrain', 'events1', 'events2'][sheet] + '.png'
    c.drawImage(
      atlas[sheet],
      (n % cols) * sw + 9,
      Math.floor(n / cols) * sh + (event ? 15 : 9),
      sw - 18,
      sh - (event ? 30 : 18),
      0,
      0,
      w,
      h,
    )
    if (!event) {
      detail = [1, 5, 5, 5, 4, 4, 7, 3, 2, 3, 6, 4, 1, 2, 1, 0, 0, 2, 7, 7][n]
      c.globalCompositeOperation = 'soft-light'
      c.globalAlpha = 0.35
      c.drawImage(raw[detail], 0, 0, w, h)
      c.globalAlpha = 1
      if (tile) wrap(c, w)
      else {
        c.globalCompositeOperation = 'destination-in'
        const g = c.createRadialGradient(128, 128, 76, 128, 128, 128)
        g.addColorStop(0, 'white')
        g.addColorStop(1, 'transparent')
        c.fillStyle = g
        c.fillRect(0, 0, w, h)
      }
    }
  } else overlay(c, id)
  const file = id + '.png',
    path = packId + '/' + file
  mkdirSync(out + '/' + packId, { recursive: true })
  writeFileSync(out + '/' + path, canvas.toBuffer('image/png'))
  ;(i >= 50 ? reports : i >= 46 ? industry : i >= 42 ? civic : event ? events : terrain).images[key] = file
  items[id] = {
    key,
    batch,
    zh,
    en: id.replaceAll('_', ' ').replace(/^./, (v) => v.toUpperCase()),
    usage,
    master,
    detail: detail === undefined ? undefined : sources[detail].id,
    path,
    w,
    h,
    mode: event ? 'inset' : tile ? 'repeat' : strip ? 'segment' : 'stamp',
    sha256: sha(out + '/' + path),
  }
}
pack('art.terrain', terrain)
pack('art.events', events)
pack('art.civic', civic)
pack('art.industry', industry)
pack('art.reports', reports)
const old = 'art/round27/'
const { locales, panels } = json(old + 'art.core/resources.json')
delete panels['art.core:vehicle']
pack('art.agenda', { locales, panels }, ['art.events@=0.35.0', 'art.economy@=0.32.0'])
for (const [name, scenario] of [
  ['channel', 'official.channel'],
  ['isles', 'ember.isles'],
]) {
  const data = json(old + name + '/resources.json')
  if (name === 'isles') data.panels['art.core:agenda_isles'].image = 'art.core:water_supply'
  pack('art.' + name, data, ['art.agenda@=0.35.0', 'art.development@=0.33.0', scenario + '@=1.0.0'])
}
for (const name of ['channel', 'isles', 'art.core'])
  for (const file of Object.values(locales)) {
    const words = json(old + name + '/' + file)
    delete words['art.core:vehicle_title']
    save('art.' + (name === 'art.core' ? 'agenda' : name) + '/' + file, words)
  }
save('layout.json', { items })
