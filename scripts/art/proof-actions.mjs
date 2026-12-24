import assert from 'node:assert/strict'
import { json } from './check.mjs'

const gold = '#f1cd91',
  ivory = '#fff2db'
const items = json('art/round30/layout.json').items

// Insert the controls over the real workshop branches in the existing map proofs.
export function mapTools({ nine, draw, label, en, context }) {
  const tool = (id, x, y, state = 'normal') => {
    nine('icon_button' + (state === 'normal' ? '' : '_' + state), x, y, 54, 54)
    context.save()
    if (state === 'disabled') context.globalAlpha = 0.42
    draw(id, x + 7, y + 7 + (state === 'pressed' ? 2 : 0), 40, 40)
    context.restore()
  }
  const clock = [
    'calendar',
    'pause',
    'play',
    'speed_low',
    'speed_mid',
    'speed_high',
    'next_hour',
    'next_day',
  ]
  nine('floating_bar', 778, 72, 480, 76)
  clock.forEach((id, i) =>
    tool(id, 787 + i * 58, 83, i === 1 ? 'selected' : i === 6 ? 'disabled' : 'normal'),
  )
  const layers = [
    'home_map',
    'center',
    'pan',
    'reset_view',
    'layers',
    'terrain',
    'political',
    'operations',
    'transport',
    'resources',
    'population',
    'fog',
  ]
  nine('floating_bar', 465, 624, 720, 76)
  layers.forEach((id, i) =>
    tool(id, 476 + i * 58, 635, i === 8 ? 'selected' : i === 4 ? 'hover' : 'normal'),
  )
  nine('tooltip', 891, 566, 154, 50)
  label(items.transport[en ? 'en-GB' : 'zh-CN'], 901, 570, 134, 42, 18, gold)
  ;['search', 'zoom_in', 'zoom_out'].forEach((id, i) =>
    tool(id, 1200, 519 + i * 58, i === 0 ? 'focus' : i === 2 ? 'pressed' : 'normal'),
  )
}

export function actionProofs({ root, report, begin, save, box, draw, label, rule, nine, context }) {
  report.actionChecks = json(root + '/actions.json')
  const batches = [
    ['A04-1', '时间与视图', 'Time and map'],
    ['A04-2', '配置与存档', 'Profiles and saves'],
    ['A04-4', '警报与回执', 'Alerts and receipts'],
    ['A04-7', '基础操作', 'Tools'],
  ]
  const list = (batch) => Object.keys(items).filter((id) => items[id].batch === batch)
  // Each entry appears on both backgrounds, in the same logical 40px slot.
  for (const tag of ['zh-CN', 'en-GB'])
    for (const scale of [1, 1.5, 2]) {
      const tr = (zh, en) => (tag === 'zh-CN' ? zh : en)
      const seen = new Set()
      begin('actions-' + tag + '-' + 720 * scale, 1280, 1320, scale)
      box(0, 0, 1280, 1320, '#0d151d')
      nine('resource_bar', -4, -4, 1288, 84)
      draw('crest', 26, 7, 62, 62)
      label(tr('基础操作图标', 'Action icons'), 108, 10, 530, 54, 29, ivory, 'left')
      label(
        'IF ENGINE    /    0.30.0      ·      96    /    ' + 40 * scale + ' px',
        680,
        11,
        558,
        54,
        20,
        gold,
        'right',
      )
      let y = 89
      for (const [batch, zh, en] of batches) {
        const group = list(batch),
          cols = group.length === 20 ? 10 : 8
        label(batch + '    /    ' + tr(zh, en), 32, y, 470, 36, 19, gold, 'left')
        rule(430, y + 18, 710)
        label('×  ' + group.length, 1150, y, 90, 36, 17, gold, 'right')
        y += 44
        group.forEach((id, i) => {
          const w = 1216 / cols,
            x = 32 + (i % cols) * w,
            t = y + Math.floor(i / cols) * 92
          box(x + 2, t, w - 4, 86, '#17242f')
          box(x + w / 2 + 1, t + 4, w / 2 - 7, 46, '#cebf9f')
          box(x + 6, t + 4, w / 2 - 7, 46, '#080e15')
          for (const frac of [0.25, 0.75]) draw(id, Math.round(x + w * frac) - 20, t + 7, 40, 40)
          label(items[id][tag], x + 3, t + 51, w - 6, 32, 16, ivory)
          seen.add(id)
        })
        y += (group.length / cols) * 92
      }
      assert.equal(seen.size, 96)
      assert.ok(y <= 1320)
      save()
    }

  // The profile sheet and receipt combine real scenario data with illustrative controls.
  for (const name of ['channel', 'isles']) {
    const d = root + '/' + name,
      p = json(d + '/preview/report.json').preview
    const data = json(d + '/summary.json')
    for (const tag of ['zh-CN', 'en-GB'])
      for (const scale of [1, 1.5, 2]) {
        const tr = (zh, en) => (tag === 'zh-CN' ? zh : en)
        const texts = json(d + '/' + tag + '.json').texts
        const scenario =
          name === 'channel' ? tr('北海', 'North Sea') : tr('余烬群岛', 'Ember Isles')
        const title = tr(p.title, texts[p.event])
        const branch = p.branches[0]
        const detail = tr(branch.option.title, texts[branch.option.key])
        const stock = report.scenarios[name].stocks
        const goods = name === 'channel' ? tr('粮食', 'Grain') : tr('淡水', 'Water')
        const start = (kind) => {
          begin(kind + '-' + name + '-' + tag + '-' + 720 * scale, 1280, 720, scale)
          draw(name === 'channel' ? 'loading_station' : 'loading_port', 0, 0, 1280, 720)
          box(0, 0, 1280, 720, '#04090d77')
        }
        const tile = (id, x, y, w, h, state = 'normal') => {
          nine(state === 'normal' ? 'secondary_button' : 'secondary_button_' + state, x, y, w, h)
          context().save()
          if (state === 'disabled') context().globalAlpha = 0.4
          draw(id, x + 10, y + h / 2 - 20, 40, 40)
          context().restore()
          label(
            items[id][tag],
            x + 56,
            y + 6,
            w - 65,
            h - 12,
            17,
            state === 'disabled' ? '#ada998' : ivory,
            'left',
            2,
          )
        }
        start('profiles')
        nine('modal_frame', 55, 40, 1170, 640)
        draw('crest', 85, 60, 62, 62)
        label(
          scenario + '    /    ' + tr('开局与恢复', 'Start and restore'),
          166,
          68,
          706,
          46,
          28,
          ivory,
          'left',
        )
        label(data.date.replaceAll('-', '.'), 885, 67, 226, 48, 22, gold, 'right')
        draw('close_button', 1149, 72, 38, 38)
        rule(94, 127, 1092)
        const headings = [
          tr('配置', 'Profiles'),
          tr('剧本', 'Scenario'),
          tr('存档', 'Saves'),
          tr('归档', 'Archives'),
          tr('模组', 'Mods'),
          tr('版本与兼容', 'Compatibility'),
        ]
        const groups = [
          ['profile', 'profile_new', 'profile_copy', 'profile_apply'],
          ['scenario', 'country', 'new_game', 'continue_game'],
          ['save', 'load', 'autosave', 'save_as'],
          ['backup', 'restore', 'offline', 'lock_file'],
          ['mod', 'enable', 'disable', 'dependency'],
          ['version', 'conflict', 'missing', 'mismatch'],
        ]
        assert.deepEqual(new Set(groups.flat()), new Set(list('A04-2')))
        groups.forEach((group, i) => {
          const y = 142 + i * 79
          label(headings[i], 94, y, 162, 62, 18, gold, 'left', 2)
          group.forEach((id, j) =>
            tile(
              id,
              264 + j * 231,
              y,
              224,
              62,
              id === 'load'
                ? 'selected'
                : id === 'restore'
                  ? 'disabled'
                  : id === 'scenario'
                    ? 'focus'
                    : 'normal',
            ),
          )
        })
        draw('lock_file', 93, 613, 40, 40)
        label(data.lock.slice(0, 16).toUpperCase(), 150, 615, 480, 36, 17, gold, 'left')
        label(p.country, 650, 615, 531, 36, 17, ivory, 'right')
        save()

        start('receipts')
        nine('modal_frame', 68, 48, 1144, 624)
        draw('dispatch_log', 106, 83, 40, 40)
        label(
          scenario + '    /    ' + tr('命令历史', 'Command log'),
          163,
          78,
          820,
          50,
          28,
          ivory,
          'left',
        )
        draw('close_button', 1130, 83, 38, 38)
        rule(95, 140, 1088)
        draw('notice', 105, 168, 40, 40)
        label(title, 164, 153, 972, 68, 24, gold, 'left', 2)
        nine('group_box', 103, 235, 1074, 177)
        draw('accepted', 128, 267, 40, 40)
        label(detail, 191, 248, 926, 74, 22, ivory, 'left', 2)
        rule(141, 322, 1000)
        draw('resolved', 128, 342, 40, 40)
        label(
          goods + '     ' + stock[0] + '    →    ' + branch.result.industry.stock,
          191,
          339,
          580,
          46,
          22,
          gold,
          'left',
        )
        label(tr('第 48 小时', 'Hour 48'), 780, 339, 347, 46, 21, ivory, 'right')
        for (const [i, id] of [
          'inbox',
          'pending',
          'timeout',
          'deadline',
          'alert',
          'rejected',
          'shortage',
          'deficit',
          'damage',
          'cut',
          'threat',
          'victory',
          'defeat',
          'report',
        ].entries()) {
          draw(id, 145 + i * 73, 454, 40, 40)
        }
        label(tr('警报与状态图例', 'Alert and status key'), 125, 501, 1030, 35, 17, gold)
        rule(95, 551, 1088)
        tile('snooze', 589, 574, 273, 62)
        tile('acknowledge', 876, 574, 287, 62, 'selected')
        save()
      }
  }
}
