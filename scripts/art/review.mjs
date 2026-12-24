// Offline proofs only. Always read the exported bitmaps and real CLI reports.
import assert from 'node:assert/strict'
import { writeFileSync, mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { GlobalFonts, loadImage } from '@napi-rs/canvas'
import opentype from 'opentype.js'
import { surface, disc, paint } from './metal.mjs'
import { art, check, json, layout, sha } from './check.mjs'
import { drawComponent } from './slices.mjs'

const root = process.argv[2],
  out = root + '/proofs'
const military = process.argv[3] === '--military'
const development = military || process.argv[3] === '--development'
const economy = development || process.argv[3] === '--economy'
const systems = economy || process.argv[3] === '--systems'
const actions = systems || process.argv[3] === '--actions'
const ui = actions || process.argv[3] === '--ui' ? json('art/round29/layout.json').items : null
const brand = !!ui || process.argv[3] === '--brand'
const specs = new Map()
for (const spec of Object.values(ui || {}))
  for (const key of Object.values(spec.states)) specs.set(key, spec)
const { assets: a, stats } = brand
  ? { assets: {}, stats: json(root + '/capacity.json') }
  : await check(root)
mkdirSync(out, { recursive: true })
const fontPath = resolve(art, layout.font)
const font = opentype.loadSync(fontPath)
assert.ok(GlobalFonts.registerFromPath(fontPath, 'HanProof'))
const ivory = '#fff2d7',
  gold = '#e6be7e'
const report = { ...stats, font: font.names.version.en, frames: {}, scenarios: {}, fallback: [] }
let c, current
function begin(name, w = 1280, h = 720, scale = 1) {
  c = surface(w, h, scale)
  current = report.frames[name] = {
    name,
    width: c.canvas.width,
    height: c.canvas.height,
    labels: [],
  }
}
function save() {
  const path = out + '/' + current.name + '.png'
  writeFileSync(path, c.canvas.toBuffer('image/png'))
  current.sha256 = sha(path)
}
function box(x, y, w, h, color) {
  c.fillStyle = color
  c.fillRect(x, y, w, h)
}
function draw(key, ...args) {
  assert.ok(a[key], key)
  c.drawImage(a[key], ...args)
}
function nine(id, x, y, w, h) {
  if (specs.has(id)) return drawComponent(c, a[id], specs.get(id), x, y, w, h)
  const src = a[id],
    n = layout.slice[id.startsWith('action_button') ? 'action_button' : id]
  assert.ok(w >= 2 * n && h >= 2 * n)
  const axis = (s, t) => [
    [0, n, 0, n],
    [n, s - 2 * n, n, t - 2 * n],
    [s - n, n, t - n, n],
  ]
  for (const [sx, sw, dx, dw] of axis(src.width, w))
    for (const [sy, sh, dy, dh] of axis(src.height, h))
      c.drawImage(src, sx, sy, sw, sh, x + dx, y + dy, dw, dh)
}
function label(text, x, y, w, h, size, color = ivory, align = 'center', lines = 1) {
  assert.ok(text)
  text = [...text]
    .map((ch) => {
      if (font.charToGlyphIndex(ch) > 0) return ch
      const code = 'U+' + ch.codePointAt(0).toString(16).toUpperCase()
      report.fallback.push(code)
      return code
    })
    .join('')
  const english = /^[\x20-\x7e]+$/.test(text)
  const parts = english ? text.split(/(?<= )/) : [...text]
  let rows, dy
  for (; size >= 13; size--) {
    c.font = size + 'px HanProof'
    const width = (t) => c.measureText(t).width
    rows = ['']
    for (const token of parts) {
      const last = rows.at(-1)
      if (width((last + token).trimEnd()) > w - 3) rows.push(token)
      else rows[rows.length - 1] += token
    }
    if (!english && rows.length === 2 && text.includes('，')) {
      const at = text.indexOf('，') + 1
      const pair = [text.slice(0, at), text.slice(at)]
      if (pair.every((s) => s && width(s) <= w - 3)) rows = pair
    }
    rows = rows.map((s) => s.trim())
    dy = Math.ceil(size * 1.28)
    if (rows.length <= lines && dy * rows.length <= h && rows.every((s) => width(s) <= w - 2)) break
  }
  assert.ok(size >= 13, 'overflow ' + text + ' in ' + current.name)
  c.save()
  c.textBaseline = 'alphabetic'
  c.textAlign = align
  c.shadowColor = '#030608'
  c.shadowBlur = 4
  c.shadowOffsetY = 2
  c.fillStyle = color
  rows.forEach((t, i) => {
    const m = c.measureText(t)
    const baseline =
      y +
      h / 2 +
      (i - (rows.length - 1) / 2) * dy +
      (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2
    assert.ok(
      baseline - m.actualBoundingBoxAscent >= y && baseline + m.actualBoundingBoxDescent <= y + h,
      text,
    )
    c.fillText(t, x + (align === 'center' ? w / 2 : align === 'left' ? 0 : w), baseline)
  })
  c.restore()
  current.labels.push({ text, rows, size, x, y, w, h })
}
function flag(key, x, y, w, h) {
  const palette = ['#7b3341', '#2d615b', '#284668', '#77482c']
  const seed = [...key].reduce((n, ch) => (n * 31 + ch.charCodeAt(0)) >>> 0, 0)
  // Keep the archived single-seat proofs stable. Mix high bits for the paired seats.
  const hash = brand ? (seed ^ (seed >>> 11)) >>> 0 : seed
  const stripe = (brand ? hash & 2 : hash & 1) ? 0.23 : 0.63
  box(x, y, w, h, palette[hash % 4])
  box(x + w * stripe, y, w * 0.12, h, '#eed49e')
  box(x, y + h * 0.43, w, h * 0.14, '#eed49e')
  disc(c, x + w * (stripe + 0.06), y + h * 0.5, h * 0.21, '#152131', '#ecc581', 1)
  return palette[hash % 4]
}
function flagFrame(key, x, y, w, h) {
  const [dx, dy] = ui?.flag_frame.padding || layout.safeInset.flag_frame
  const color = flag(key, x + dx - 1, y + dy - 1, w - 2 * dx + 2, h - 2 * dy + 2)
  nine('flag_frame', x, y, w, h)
  return color
}
function unit(key, x, y, count, rank) {
  c.save()
  c.translate(x, y)
  c.scale(0.72, 0.72)
  draw('infantry', 0, 0)
  const areas = layout.infantry
  flag(key, ...areas.flag)
  label('★'.repeat(rank), ...areas.rank, 16, gold)
  label(String(count), ...areas.count, 24)
  c.restore()
}
function rule(x, y, w) {
  const g = c.createLinearGradient(x, 0, x + w, 0)
  for (const [at, col] of [
    [0, '#b8874400'],
    [0.5, gold],
    [1, '#b8874400'],
  ])
    g.addColorStop(at, col)
  box(x, y, w, 1, g)
}
function button(state, title, x, y, w, h, icon) {
  nine((ui?.action_button.states || layout.states)[state], x, y, w, h)
  const pad = icon ? 67 : 20
  if (icon) draw(icon, x + 15, y + h / 2 - 21, 42, 42)
  const ink = state === 'disabled' ? '#999992' : ivory
  label(
    title,
    x + pad,
    y + 8 + (state === 'pressed' ? 2 : 0),
    w - pad - 20,
    h - 16,
    20,
    ink,
    icon ? 'left' : 'center',
    3,
  )
}
function menu(scale) {
  begin('menu-' + 720 * scale, 1280, 720, scale)
  draw('menu_scene', 0, 0, 1280, 720)
  draw('crest', 136, 100, 158, 158)
  rule(56, 275, 320)
  for (const [i, t] of ['新游戏', '读取存档', '多人大厅', '设置'].entries())
    button(i === 0 ? 'selected' : 'normal', t, 83, 305 + i * 72, 264, 56)
  save()
}
async function scenario(name, entry, map, background, expected) {
  const dir = root + '/' + name,
    p = json(dir + '/preview/report.json').preview
  const data = json(dir + '/summary.json'),
    labels = json(map).style.labels
  const src = json(entry).rules.events.find((e) => e.id === p.event)
  const sea = name === 'isles',
    bg = await loadImage(art + '/masters/' + background + '.png')
  const stocks = [p.initial.industry.stock]
  assert.equal(p.title, src.title)
  assert.equal(p.branches.length, 2)
  for (const b of p.branches) {
    assert.equal(b.option.title, src.options.find((o) => o.id === b.option.key).title)
    assert.ok(b.option.available && b.immediate.tick === 2 && b.result.tick === 48)
    stocks.push(b.immediate.industry.stock, b.result.industry.stock)
  }
  assert.deepEqual(stocks, expected)
  report.scenarios[name] = { event: p.event, stocks, lock: data.lock }
  for (const en of [false, true])
    for (const scale of [1, 1.5, 2]) {
      const tag = en ? 'en-GB' : 'zh-CN',
        strings = json(dir + '/' + tag + '.json').texts
      const text = (key, raw) => (en ? strings[key] : raw)
      const country = en ? (sea ? 'Aurora League' : 'France') : labels[p.country]
      const place = en ? (sea ? 'Mist Harbor' : 'Lille') : labels[p.region]
      const stock = en
        ? (sea ? 'Water' : 'Grain') + '   ' + stocks[0]
        : sea
          ? '淡水库存  ' + stocks[0] + ' 份'
          : '粮食库存  ' + stocks[0] + ' 箱'
      begin(name + '-' + tag + '-' + 720 * scale, 1280, 720, scale)
      c.drawImage(bg, 0, 0, 1280, 720)
      const shade = c.createLinearGradient(0, 0, 700, 0)
      shade.addColorStop(0, '#03070988')
      shade.addColorStop(1, '#03070900')
      box(0, 0, 700, 720, shade)
      if (ui) nine('resource_bar', -4, -4, 1288, 62)
      else nine('agenda_frame', -17, -16, 1314, 76)
      draw('crest', 12, 2, 49, 49)
      if (ui) flagFrame(p.country, 69, 0, 96, 54)
      else flagFrame(p.country, 69, -2, 96, 58)
      label(country, 174, 4, 264, 46, 25, ivory, 'left')
      draw('coordination', 482, 6, 39, 39)
      label(en ? 'National agenda' : '国家议案', 531, 4, 237, 44, 20, gold, 'left')
      if (!sea) draw('grain_crate', 775, 7, 38, 38)
      label(stock, 815, 5, 190, 41, 20)
      if (ui) nine('clock_mount', 1036, 2, 224, 50)
      label(data.date.replaceAll('-', '.'), 1048, 4, 200, 44, 23)
      const x = 43,
        w = 398
      c.save()
      c.shadowColor = '#000d'
      c.shadowBlur = 24
      box(x + 6, 117, w - 12, 512, '#131821')
      c.restore()
      nine('agenda_frame', x, 107, w, 532)
      rule(x + 23, 135, w - 46)
      disc(c, x + w / 2, 119, 36, '#101b26', gold, 2)
      if (ui) {
        draw('medal_mount', x + w / 2 - 40, 79, 80, 80)
        draw('close_button', x + w - 48, 116, 36, 36)
      }
      draw('coordination', x + w / 2 - 23, 96, 46, 46)
      label(text(p.event, p.title), x + 20, 159, w - 40, 65, 27, ivory, 'center', 2)
      box(x + 20, 232, w - 40, 152, '#bb9157')
      if (sea)
        c.drawImage(
          bg,
          bg.width * 0.5,
          bg.height * 0.29,
          bg.width * 0.44,
          bg.height * 0.326,
          x + 22,
          234,
          w - 44,
          148,
        )
      else draw('grain_depot', x + 22, 234, w - 44, 148)
      if (ui) nine('image_frame', x + 16, 228, w - 32, 160)
      if (!sea) draw('grain_crate', x + 77, 392, 42, 42)
      label(stock, x + (sea ? 0 : 22), 390, w, 44, 22)
      rule(x + 20, 438, w - 40)
      p.branches.forEach(({ option: o }, i) => {
        const icon = sea ? null : layout.bindings[o.key].split(':')[1]
        button(
          i === 0 ? 'selected' : 'normal',
          text(o.key, o.title),
          x + 17,
          447 + i * 85,
          w - 34,
          80,
          icon,
        )
      })
      const px = sea ? 902 : 828,
        py = sea ? 385 : 331
      unit(p.country, px - 36, py - 106, sea ? 1 : 3, 2)
      disc(c, px, py, 15, '#19160cc0', '#ffce75', 2)
      disc(c, px, py, 8, '#e6b86b', '#291b0e', 3)
      c.save()
      c.shadowBlur = 7
      c.shadowColor = '#000'
      if (!ui) box(px + 22, py - 21, 164, 42, '#0f1419a0')
      c.restore()
      if (ui) {
        draw('target_ring_selected', px - 32, py - 32, 64, 64)
        nine('place_label', px + 34, py - 22, 184, 44)
      }
      label(place, px + (ui ? 47 : 25), py - 20, 158, 40, 25)
      if (actions) {
        const { mapTools } = await import('./proof-actions.mjs')
        mapTools({ nine, draw, label, en, context: c })
      } else {
        nine(ui ? 'icon_button' : 'action_button', 1197, 637, 61, 61)
        draw('zoom_in', 1208, 647, 40, 40)
      }
      save()
    }
}
if (brand) {
  if (actions) {
    const pack = 'art/round30/art.actions'
    for (const [key, file] of Object.entries(json(pack + '/resources.json').icons))
      a[key.split(':')[1]] = await loadImage(pack + '/' + file)
  }
  if (military) for (const id of ['infantry','truck'])
    a[id] = await loadImage(art + '/art.core/' + id + '.png')
  // Preserve the original contact sheet and historical scenario proofs.
  if (economy) for (const id of ['mill', 'grain_crate', 'industrial_methods', 'coordination']) {
    const file = json(art + '/art.core/resources.json').icons['art.core:' + id]
    a[id] = await loadImage(art + '/art.core/' + file)
  }
  const { brandProofs } = await import('./proof-brand.mjs')
  await brandProofs({
    root,
    a,
    report,
    begin,
    save,
    box,
    draw,
    button,
    label,
    rule,
    flagFrame,
    nine,
    context: () => c,
    frame: () => current,
    ui,
  })
} else {
  for (const scale of [1, 1.5, 2]) menu(scale)
}
await scenario(
  'channel',
  'packs/sample.northsea/ration.json',
  'packs/sample.northsea/map.json',
  'coast',
  [84, 96, 92, 84, 88],
)
await scenario(
  'isles',
  'packs/ember.isles/cistern.json',
  'packs/ember.isles/isles.json',
  'isles',
  [22, 18, 34, 32, 40],
)
// Check the actual rendered edges, including the right/bottom of supersampled plates.
if (ui) {
  const { componentProofs } = await import('./proof-ui.mjs')
  await componentProofs({
    root,
    ui,
    a,
    report,
    begin,
    save,
    box,
    draw,
    button,
    label,
    rule,
    flagFrame,
    nine,
    context: () => c,
    frame: () => current,
  })
}
if (actions) {
  const { actionProofs } = await import('./proof-actions.mjs')
  actionProofs({ root, report, begin, save, box, draw, label, rule, nine, context: () => c })
}
if (systems) {
  const { systemProofs } = await import('./proof-systems.mjs')
  await systemProofs({ root, a, report, begin, save, box, draw, label, rule, nine, flagFrame, context: () => c })
}
for (const id of ['agenda_frame', 'flag_frame', 'infantry', ...Object.values(layout.states)]) {
  const src = a[id],
    w = src.width,
    h = src.height,
    t = surface(w, h)
  t.drawImage(src, 0, 0)
  for (const [x, y] of [
    [0, 0],
    [w - 1, 0],
    [0, h - 1],
    [w - 1, h - 1],
  ]) {
    assert.equal(t.getImageData(x, y, 1, 1).data[3], 0, id)
  }
  const inset = specs.has(id) ? 8 : 4
  for (const [x, y] of [
    [inset, h / 2],
    [w - inset - 1, h / 2],
    [w / 2, inset],
    [w / 2, h - inset - 1],
  ]) {
    assert.ok(t.getImageData(x, y, 1, 1).data[3] > 200, id)
  }
  if (id === 'flag_frame') assert.equal(t.getImageData(w / 2, h / 2, 1, 1).data[3], 0)
}
begin('contact', 1440, 920)
box(0, 0, 1440, 920, '#10171d')
draw('crest', 38, 15, 80, 80)
label('军情室   /   通用美术首件', 140, 25, 600, 52, 32, ivory, 'left')
label('27    ·    15 件试装', 1030, 28, 350, 48, 22, gold, 'right')
rule(30, 102, 1380)
for (const [i, [id, title]] of [
  ['zoom_in', '放大'],
  ['grain_crate', '粮箱'],
  ['mill', '磨坊'],
  ['industrial_methods', '工业组织'],
  ['coordination', '统筹调度'],
].entries()) {
  const x = 48 + i * 178
  draw(id, x, 132, 80, 80)
  draw(id, x + 96, 155, 40, 40)
  label(title, x, 216, 135, 32, 18)
}
draw('infantry', 1000, 125)
unit('ember.isles:aurora', 1212, 138, 99, 3)
label('步兵牌    /    国别、数量与星级', 971, 215, 400, 34, 18)
const captions = ['默认', '悬停', '按下', '选中', '禁用', '键盘焦点']
for (const [i, state] of Object.keys(layout.states).entries())
  button(state, captions[i], 44 + i * 227, 276, 217, 64)
nine('agenda_frame', 35, 371, 350, 478)
draw('person_silhouette', 115, 400, 180, 225)
label('临时委员', 66, 644, 286, 45, 23)
label('物资调度处  /  值班主任', 57, 691, 306, 38, 18, gold)
flagFrame('ns:fra', 88, 747, 110, 72)
flagFrame('ember.isles:aurora', 218, 747, 110, 72)
draw('grain_depot', 418, 379, 288, 120)
draw('truck', 734, 379, 288, 120)
label('粮站调拨    /    288 × 120', 413, 503, 298, 46, 18)
label('通用运输车    /    288 × 120', 728, 503, 302, 46, 18)
draw('menu_scene', 418, 572, 316, 178)
label('军情室背景', 418, 754, 316, 40, 19)
for (const [i, size] of [28, 56, 112].entries()) {
  const count = [8, 4, 2][i]
  const x = 780 + i * 212
  c.save()
  c.beginPath()
  c.rect(x, 572, 190, 178)
  c.clip()
  for (let j = 0; j < count; j++)
    for (let k = 0; k < count; k++) draw('farmland', x + j * size, 572 + k * size, size, size)
  c.restore()
  label(['田野  /  远', '田野  /  中', '田野  /  近'][i], x, 754, 190, 40, 18)
}
box(1056, 381, 321, 120, '#d6c9ab')
draw('truck', 1072, 381, 288, 120)
label('浅色底透明边缘', 1056, 503, 321, 46, 18)
label(
  '0    /    18,446,744,073,709,551,615    /    −9,223,372,036,854,775,808',
  416,
  810,
  990,
  42,
  21,
  ivory,
  'left',
)
label(
  '北岸补给调度与沿海联合运输管理局    /    North Coast    /    字形回退  \u{10ffff}',
  416,
  861,
  990,
  34,
  18,
  gold,
  'left',
)
assert.deepEqual(report.fallback, ['U+10FFFF'])
save()
begin('tile', 1024, 1024)
for (const x of [0, 512]) for (const y of [0, 512]) draw('farmland', x, y)
save()
if (economy) {
  const { economyProofs } = await import('./proof-economy.mjs')
  await economyProofs({ root, report, begin, save, box, label, rule, nine, context: () => c })
}
assert.deepEqual(report.fallback, ['U+10FFFF'])
if (development) {
  const { developmentProofs } = await import('./proof-development.mjs')
  await developmentProofs({ root, report, begin, save, box, label, rule, nine, context: () => c })
  assert.deepEqual(report.fallback, ['U+10FFFF'])
}
if (military) {
  const { militaryProofs } = await import('./proof-military.mjs')
  await militaryProofs({ flag, root, report, begin, save, box, label, nine, context: () => c })
  assert.deepEqual(report.fallback, ['U+10FFFF'])
}
writeFileSync(out + '/report.json', JSON.stringify(report, null, 2) + '\n')
console.log(Object.keys(report.frames).length, 'proofs, label bounds and glyph coverage checked')
