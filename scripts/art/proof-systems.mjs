import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { json } from './check.mjs'

const gold = '#f0c787', ivory = '#fff2d7'
const layout = json('art/round31/layout.json')
const basic = json('art/round30/layout.json').items
const labels = { ...basic, ...layout.items }
const batch = (id) => Object.keys(layout.items).filter((key) => labels[key].batch === id)
const systems = batch('A04-3'), room = batch('A04-5'), preferences = batch('A04-6')
const comparisons = [
  ['home_map', 'political', 'politics'],
  ['population', 'census', 'coalition'],
  ['operations', 'military', 'attack'],
  ['transport', 'logistics', 'dispatch'],
  ['damage', 'industry', 'mobilize'],
  ['authorize', 'mandate', 'permissions'],
  ['check', 'accepted', 'ready'],
  ['rejected', 'cancel_ready', 'kick'],
  ['play', 'launch', 'research'],
  ['enter_room', 'leave_room', 'host'],
  ['claim_seat', 'swap_seat', 'invite'],
  ['delegate', 'takeover', 'spectate'],
  ['offline', 'disconnect', 'reconnect'],
  ['refresh', 'sync', 'resend'],
  ['profile', 'settings', 'defaults'],
  ['maximize', 'fullscreen', 'display'],
  ['sound', 'mute', 'reduce_motion'],
  ['info', 'cancel_ready', 'contrast'],
]

export async function systemProofs({
  root, a, report, begin, save, box, draw, label, rule, nine, flagFrame, context,
}) {
  report.systemChecks = { ...json(root + '/systems.json'), comparisons }
  for (const id of Object.keys(layout.items)) {
    assert.ok(!a[id], id)
    a[id] = await loadImage('art/round31/art.systems/' + id + '.png')
  }
  assert.deepEqual([systems.length, room.length, preferences.length], [56, 20, 12])
  function icon(id, x, y, state) {
    const c = context()
    c.save()
    if (state === 'disabled') c.globalAlpha = layout.disabledOpacity
    draw(id, x, y + (state === 'pressed' ? 2 : 0), 40, 40)
    c.restore()
  }
  function tool(id, x, y, state = 'normal') {
    nine(state === 'normal' ? 'icon_button' : 'icon_button_' + state, x, y, 54, 54)
    icon(id, x + 7, y + 7, state)
  }
  for (const tag of ['zh-CN', 'en-GB'])
    for (const scale of [1, 1.5, 2]) {
      const tr = (zh, en) => tag === 'zh-CN' ? zh : en
      const suffix = '-' + tag + '-' + 720 * scale
      const title = (id) => labels[id][tag]
      function tile(id, x, y, w, state = 'normal') {
        nine(state === 'normal' ? 'secondary_button' : 'secondary_button_' + state, x, y, w, 58)
        icon(id, x + 7, y + 9, state)
        label(title(id), x + 49, y + 5, w - 58, 48, 17, state === 'disabled' ? '#aca99e' : ivory, 'left', tr(1, 2))
      }
      function header(name, height, heading, note) {
        begin(name + suffix, 1280, height, scale)
        box(0, 0, 1280, height, '#0b131b')
        nine('resource_bar', -4, -4, 1288, 82)
        draw('crest', 24, 5, 62, 62)
        label(heading, 106, 8, 500, 54, 28, ivory, 'left')
        label(note + '    /    ' + scale * 40 + ' px', 615, 8, 625, 54, 19, gold, 'right')
      }
      header('systems', 1476, tr('系统操作图标', 'System controls'),
        tr('88 项    ·    深底、浅底、禁用', '88 icons    ·    Dark, light, disabled'))
      const seen = new Set()
      let y = 84
      for (const [group, heading, cols] of [
        [systems, tr('七系统与命令', 'Systems and orders'), 8],
        [room, tr('房间与席位', 'Room and seats'), 8],
        [preferences, tr('设置与辅助操作', 'Preferences and accessibility'), 6],
      ]) {
        label(labels[group[0]].batch + '   /   ' + heading, 32, y, 530, 36, 19, gold, 'left')
        rule(520, y + 18, 610)
        label('×  ' + group.length, 1140, y, 92, 36, 18, gold, 'right')
        y += 42
        group.forEach((id, i) => {
          const colsHere = Math.min(cols, group.length - Math.floor(i / cols) * cols)
          const w = 1232 / colsHere, x = Math.round(24 + i % cols * w)
          const mid = Math.round(x + w / 2), top = y + Math.floor(i / cols) * 104
          box(x + 2, top, Math.floor(w) - 4, 98, '#17242f')
          box(mid - 72, top + 6, 45, 50, '#070e14')
          box(mid - 26, top + 6, 45, 50, '#cebf9f')
          icon(id, mid - 70, top + 11)
          icon(id, mid - 24, top + 11)
          tool(id, mid + 19, top + 4, 'disabled')
          label(title(id), x + 4, top + 59, w - 8, 36, 16, ivory, 'center', 2)
          seen.add(id)
        })
        y += Math.ceil(group.length / cols) * 104
      }
      assert.equal(seen.size, 88)
      assert.ok(y <= 1476)
      save()

      header('compare', 1040, tr('近义操作对照', 'Similar controls'),
        tr('第 30、31 轮    ·    常态与禁用', 'Rounds 30 and 31    ·    Normal and disabled'))
      comparisons.forEach((group, i) => {
        const x = 24 + 624 * Math.floor(i / 9), y = 90 + (i % 9) * 104
        box(x, y, 608, 98, i % 2 ? '#172a39' : '#14212d')
        group.forEach((id, j) => {
          const left = x + 202 * j
          tool(id, left + 43, y + 5)
          tool(id, left + 103, y + 5, 'disabled')
          label(title(id), left + 5, y + 60, 192, 32, 17, basic[id] ? gold : ivory)
        })
      })
      save()

      begin('preferences' + suffix, 1280, 720, scale)
      draw('menu_scene', 0, 0, 1280, 720)
      nine('modal_frame', 167, 52, 946, 616)
      icon('settings', 206, 84)
      label(tr('偏好设置', 'Preferences'), 268, 80, 400, 48, 28, ivory, 'left')
      draw('close_button', 1038, 87, 36, 36)
      rule(205, 142, 870)
      const options = [
        ['language', tr('简体中文', 'English')], ['display', tr('窗口模式', 'Windowed')],
        ['sound', '75%'], ['fullscreen', '1920 × 1080'],
        ['mute', false], ['text_size', '100%'],
        ['keybind', tr('自定义', 'Custom')], ['contrast', true],
        ['reduce_motion', true], ['color_blind', false],
      ]
      options.forEach(([id, value], i) => {
        const x = 203 + i % 2 * 448, y = 164 + Math.floor(i / 2) * 76
        nine('secondary_button' + (id === 'language' ? '_focus' : ''), x, y, 426, 66)
        icon(id, x + 14, y + 13)
        label(title(id), x + 69, y + 9, 183, 48, 18, ivory, 'left', 2)
        if (typeof value === 'boolean') draw(value ? 'toggle_selected' : 'toggle', x + 337, y + 17, 62, 32)
        else label(value, x + 253, y + 9, 150, 48, 17, gold, 'right')
      })
      rule(205, 552, 870)
      tile('defaults', 203, 574, 228)
      tile('back', 668, 574, 193)
      tile('check', 882, 574, 193, 'selected')
      save()

      for (const name of ['channel', 'isles']) {
        const sea = name === 'isles'
        const scenario = sea ? tr('余烬群岛', 'Ember Isles') : tr('北海', 'North Sea')
        const config = json('docs/examples/' + name + '-room.json')
        const map = json(sea ? 'packs/ember.isles/isles.json' : 'packs/sample.northsea/map.json')
        const english = sea ? ['Aurora League', 'Coral Federation'] : ['France', 'Belgium']
        const dir = root + '/' + name
        const p = json(dir + '/preview/report.json').preview
        const texts = json(dir + '/' + tag + '.json').texts
        begin('commands-' + name + suffix, 1280, 720, scale)
        draw(sea ? 'loading_port' : 'loading_station', 0, 0, 1280, 720)
        box(0, 0, 1280, 720, '#080e1580')
        nine('resource_bar', -4, -4, 1288, 76)
        draw('crest', 19, 4, 60, 60)
        label(scenario + '    /    ' + tr('联合指挥', 'Joint command'), 96, 7, 540, 54, 26, ivory, 'left')
        label(json(dir + '/summary.json').date.replaceAll('-', '.'), 926, 6, 236, 54, 21, gold, 'right')
        tool('settings', 1198, 7)
        nine('modal_frame', 24, 94, 1232, 602)
        const groups = new Map()
        for (const id of systems) {
          const group = labels[id].usage.split('／')[0]
          if (!groups.has(group)) groups.set(group, [])
          groups.get(group).push(id)
        }
        assert.equal(groups.size, 7)
        for (const [i, ids] of [...groups.values()].entries()) {
          assert.equal(ids.length, 8)
          const y = 122 + i * 70
          ids.forEach((id, j) => {
            const state = ['declare_war', 'suspend', 'attack'].includes(id) ? 'disabled'
              : id === 'logistics' ? 'selected' : id === 'agenda' ? 'focus'
              : id === 'ration' ? 'hover' : id === 'dispatch' ? 'pressed' : 'normal'
            tile(id, 48 + 148 * j, y, 148, state)
          })
        }
        rule(56, 613, 1160)
        icon('inbox', 58, 628)
        label(tr(p.title, texts[p.event]), 115, 621, 811, 54, 18, ivory, 'left', 2)
        label((sea ? tr('淡水', 'Water') : tr('粮食', 'Grain')) + '    ' +
          p.initial.industry.stock, 937, 621, 261, 54, 21, gold, 'right')
        save()

        begin('seats-' + name + suffix, 1280, 720, scale)
        draw('lobby_scene', 0, 0, 1280, 720)
        nine('modal_frame', 91, 40, 1098, 640)
        icon('host', 135, 72)
        label(scenario + '    /    ' + tr('联机房间', 'Multiplayer room'), 194, 67, 550, 50, 27, ivory, 'left')
        label(tr('重连时限', 'Reconnect within') + '   ' + config.settings.grace_ms / 1000 + ' s',
          771, 67, 371, 50, 19, gold, 'right')
        rule(136, 133, 1008)
        const seen = new Set()
        function action(id, x, y, w, state) {
          seen.add(id)
          tile(id, x, y, w, state)
        }
        for (const [i, key] of config.countries.entries()) {
          const y = 154 + 109 * i
          nine(i ? 'seat_card' : 'seat_card_selected', 134, y, 1012, 97)
          flagFrame(key, 155, y + 20, 86, 56)
          label(tr(map.style.labels[key], english[i]), 266, y + 9, 247, 42, 20, ivory, 'left')
          label(title(i ? 'disconnect' : 'ready'), 266, y + 49, 233, 33, 17, gold, 'left')
          const commands = i ? ['reconnect', 'delegate', 'kick'] : ['cancel_ready', 'permissions', 'takeover']
          commands.forEach((id, j) => action(id, 518 + j * 203, y + 19, 191,
            id === 'reconnect' ? 'focus' : ['takeover', 'kick'].includes(id) ? 'disabled' : 'normal'))
        }
        const remaining = room.filter((id) => !seen.has(id) && !['host', 'disconnect', 'ready', 'launch'].includes(id))
        assert.equal(remaining.length, 10)
        remaining.forEach((id, i) => action(id, 136 + i % 5 * 204, 389 + Math.floor(i / 5) * 72, 192,
          ['enter_room', 'claim_seat', 'swap_seat'].includes(id) ? 'disabled' : 'normal'))
        rule(136, 546, 1008)
        icon('disconnect', 139, 590)
        label(tr('等待另一席重连', 'Waiting for the other seat to reconnect'), 195, 583, 495, 52, 18, gold, 'left')
        action('ready', 716, 580, 192, 'selected')
        action('launch', 918, 580, 226, 'disabled')
        save()
      }
    }
}
