import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { json, rows } from './check.mjs'

export async function brandProofs({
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
  context,
  frame,
  ui,
}) {
  const spec = json('art/round28/layout.json')
  const scenes = Object.keys(spec.scenes)
  const gold = '#f6d495'
  for (const dir of [
    root + '/fixtures/trial',
    ...(ui ? ['art/round29/art.ui'] : []),
    'art/round28/packs/art.core',
    ...scenes.map((id) => 'art/round28/packs/' + id),
  ]) {
    const catalog = json(dir + '/resources.json')
    for (const [key, file] of Object.entries({ ...catalog.images, ...catalog.icons })) {
      const id = key.split(':')[1]
      assert.ok(!a[id])
      a[id] = await loadImage(dir + '/' + file)
    }
  }
  const countries = {
    channel: json('packs/sample.northsea/map.json').style.labels,
    isles: json('packs/ember.isles/isles.json').style.labels,
  }
  const english = {
    'ns:fra': 'France',
    'ns:bel': 'Belgium',
    'ember.isles:aurora': 'Aurora League',
    'ember.isles:coral': 'Coral Federation',
  }
  const samples = [
    [1280, 1],
    [1280, 1.5],
    [1280, 2],
    [1152, 1],
    [1680, 1],
  ]
  const progress = { loading_station: 0, loading_port: 37, loading_factory: 82, loading_radio: 100 }
  const loading = {
    loading_station: ['读取剧本', 'Reading scenario'],
    loading_port: ['载入地图', 'Loading map'],
    loading_factory: ['准备生产数据', 'Preparing industry'],
    loading_radio: ['同步完成', 'Synchronisation complete'],
  }
  for (const scene of scenes) {
    const isLoad = scene in progress
    const variants = ['country_scene', 'lobby_scene'].includes(scene) ? ['channel', 'isles'] : ['']
    for (const variant of variants)
      for (const [tag, mark] of Object.entries(spec.wordmarks))
        for (const [w, scale] of samples) {
          const en = tag === 'en-GB'
          const choose = (zh, eng) => (en ? eng : zh)
          const name = [scene, variant, tag, w * scale + 'x' + 720 * scale]
            .filter(Boolean)
            .join('-')
          begin(name, w, 720, scale)
          const c = context(),
            cfg = spec.scenes[scene]
          const factor = Math.max(w / 1920, 720 / 1080)
          const bw = 1920 * factor,
            bh = 1080 * factor
          const [fx, fy] = cfg.focus
          draw(scene, (w - bw) * fx, (720 - bh) * fy, bw, bh)
          const [left, y, sw, sh] = cfg.safe
          const x = isLoad ? left + (w - 1280) / 2 : left
          const center = x + sw / 2
          frame().safe = [x, y, sw, sh]
          assert.ok(x >= 0 && y >= 0 && x + sw <= w && y + sh <= 720)
          assert.ok(fx * w > x + sw || fy * 720 < y, scene)
          const shade = isLoad
            ? c.createLinearGradient(0, 470, 0, 720)
            : c.createLinearGradient(0, 0, 550, 0)
          shade.addColorStop(0, isLoad ? '#05091000' : '#060b12d9')
          shade.addColorStop(0.6, isLoad ? '#050910c5' : '#060b12a0')
          shade.addColorStop(1, isLoad ? '#050910fe' : '#060b1200')
          box(0, 0, w, 720, shade)
          if (scene === 'key_visual' || scene === 'menu_scene') {
            const menu = scene === 'menu_scene'
            const width = menu ? 310 : 370,
              size = menu ? 138 : 191
            draw('crest', center - size / 2, menu ? 58 : 181, size, size)
            draw(mark, center - width / 2, menu ? 199 : 382, width, (width * 300) / 960)
            if (menu) {
              const items = choose(
                ['新游戏', '读取存档', '多人大厅', '设置'],
                ['New game', 'Load game', 'Multiplayer', 'Settings'],
              )
              items.forEach((t, i) =>
                button(i ? 'normal' : 'selected', t, center - 135, 336 + i * 70, 270, 56),
              )
            }
          } else if (isLoad) {
            const pct = progress[scene]
            draw('crest', x + 12, 590, 66, 66)
            label(loading[scene][Number(en)], x + 96, 604, sw - 240, 42, 24, undefined, 'left')
            label(pct + '%', x + sw - 130, 604, 112, 42, 24, gold, 'right')
            if (ui) {
              nine('progress', x + 18, 656, sw - 36, 18)
              if (pct) nine('range_fill', x + 24, 660, ((sw - 48) * pct) / 100, 10)
            } else {
              box(x + 18, 662, sw - 36, 9, '#b18d58')
              box(x + 19, 663, sw - 38, 7, '#101921')
              box(x + 20, 664, ((sw - 40) * pct) / 100, 5, gold)
            }
          } else {
            const lobby = scene === 'lobby_scene'
            const title = lobby
              ? choose('多人大厅', 'Multiplayer')
              : variant
                ? choose('选择国家', 'Choose country')
                : choose('选择剧本', 'Choose scenario')
            nine(ui ? 'modal_frame' : 'agenda_frame', x + 12, 104, sw - 24, 520)
            draw('crest', center - 52, 54, 104, 104)
            label(title, x + 20, 164, sw - 40, 51, 29)
            rule(x + 32, 227, sw - 64)
            const names = choose(['北海沿岸', '余烬群岛'], ['North Sea Coast', 'Ember Isles'])
            if (!variant) {
              for (const [i, t] of names.entries()) {
                const top = 251 + i * 114
                nine(i ? 'action_button_selected' : 'action_button', x + 38, top, sw - 76, 98)
                label(t, x + 56, top + 12, sw - 112, 38, 22)
                label(
                  json(root + '/' + ['channel', 'isles'][i] + '/summary.json').date.replaceAll(
                    '-',
                    '.',
                  ),
                  x + 56,
                  top + 52,
                  sw - 112,
                  32,
                  17,
                  gold,
                )
              }
            } else {
              label(names[Number(variant === 'isles')], x + 24, 247, sw - 48, 39, 22, gold)
              const seats = json('docs/examples/' + variant + '-room.json').countries
              const colors = new Set()
              for (const [i, key] of seats.entries()) {
                const top = 310 + i * 82
                if (ui) {
                  nine(i ? 'seat_card' : 'seat_card_selected', x + 32, top - 8, sw - 64, 76)
                  if (lobby)
                    draw(i ? 'ready_light' : 'ready_light_ready', x + sw - 77, top + 18, 28, 28)
                }
                const color = flagFrame(key, x + 42, top, 86, 56)
                assert.ok(!colors.has(color), 'duplicate seat colour ' + key)
                colors.add(color)
                const country = en ? english[key] : countries[variant][key]
                label(country, x + 140, top, sw - (ui ? 220 : 174), 33, 19, undefined, 'left')
                const status = lobby
                  ? i
                    ? choose('等待准备', 'Waiting')
                    : choose('已准备', 'Ready')
                  : i
                    ? choose('可选', 'Available')
                    : choose('已选择', 'Selected')
                label(status, x + 140, top + 34, sw - 174, 26, 16, gold, 'left')
              }
            }
            rule(x + 32, 499, sw - 64)
            button(
              lobby ? 'disabled' : 'selected',
              lobby ? choose('开始游戏', 'Start game') : choose('继续', 'Continue'),
              x + 50,
              529,
              sw - 100,
              56,
            )
          }
          for (const l of frame().labels)
            assert.ok(
              l.x >= x && l.y >= y && l.x + l.w <= x + sw && l.y + l.h <= y + sh,
              name + ' ' + l.text,
            )
          save()
        }
  }
  assert.equal(Object.keys(report.frames).length, 110)
  assert.deepEqual(report.fallback, [])
  begin('brand', 1560, 1150)
  box(0, 0, 1560, 1150, '#0d141c')
  draw('crest', 52, 22, 132, 132)
  draw('wordmark_zh', 205, 34, 340, 106.25)
  draw('wordmark_en', 600, 34, 340, 106.25)
  label('第 28 轮    /    品牌与背景', 1000, 42, 504, 44, 27, gold, 'right')
  label('A01  +  A02      ·      12 项', 1000, 93, 504, 34, 19, undefined, 'right')
  rule(30, 169, 1500)
  for (const [i, id] of scenes.entries()) {
    const x = 36 + (i % 3) * 504,
      y = 196 + Math.floor(i / 3) * 318
    box(x - 1, y - 1, 482, 272, '#b3975e')
    draw(id, x, y, 480, 270)
    const item = rows('core').find((row) => row.资源键 === 'art.core:' + id)
    label(item.名称, x, y + 276, 480, 30, 18)
  }
  save()
}
