import assert from 'node:assert/strict'
import { rows, json } from './check.mjs'

// Review every exported state, then try a working set of controls over both scenes.
export async function componentProofs({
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
  context,
  frame,
}) {
  const gold = '#f0c986',
    ivory = '#fff2d7',
    quiet = '#d2c6ae'
  const stateNames = {
    normal: '默认',
    hover: '悬停',
    pressed: '按下',
    selected: '选中',
    disabled: '禁用',
    focus: '焦点',
    ready: '已准备',
    lost: '断线',
    busy: '同步中',
    complete: '完成',
    low: '低延迟',
    medium: '中延迟',
    high: '高延迟',
    warning: '警告',
    offline: '离线',
    active: '活跃',
  }
  const inventory = rows('core').filter((r) => r.交付轮次 === '29')
  const seen = new Set()
  const header = (title, sub) => {
    box(0, 0, 1600, 1400, '#10171e')
    draw('crest', 32, 12, 76, 76)
    label(title, 130, 18, 940, 60, 28, ivory, 'left')
    label(sub, 995, 23, 565, 48, 18, gold, 'right')
    rule(22, 97, 1556)
  }
  for (const batch of rows('batches').filter((b) => b.交付轮次 === '29')) {
    const group = inventory.filter((r) => r.批次 === batch.批次)
    for (let off = 0; off < group.length; off += 10) {
      const page = group.slice(off, off + 10)
      begin(batch.批次 + '-' + (1 + off / 10), 1600, 126 + page.length * 112)
      header(
        batch.子项,
        'IF Engine     /     ' +
          batch.批次 +
          '     ·     ' +
          (off + 1) +
          ' – ' +
          (off + page.length),
      )
      for (const [i, row] of page.entries()) {
        const id = row.资源键.split(':')[1],
          {
            states,
            size: [w, h],
          } = ui[id]
        const t = 110 + i * 112
        label(row.名称, 38, t + 12, 240, 36, 20, ivory, 'left')
        label(id, 38, t + 51, 246, 28, 16, gold, 'left')
        if (i % 2 === 0) box(290, t, 1280, 108, '#ffffff07')
        for (const [j, [state, key]] of Object.entries(states).entries()) {
          const x = 290 + j * 214
          const factor = Math.min(1, 200 / w, 76 / h)
          draw(
            key,
            x + (204 - w * factor) / 2,
            t + 2 + (76 - h * factor) / 2,
            w * factor,
            h * factor,
          )
          label(stateNames[state], x, t + 80, 204, 24, 14, quiet)
          seen.add(key)
        }
        if (Object.keys(states).length === 1) {
          for (const [k, color] of ['#05090e', '#bea986'].entries()) {
            const x = 518 + k * 520
            box(x, t + 6, 506, 94, color)
            if (ui[id].slice && ui[id].slice[1] + ui[id].slice[3] < 84)
              nine(id, x + 22, t + 11, 462, Math.min(h, 84))
            else {
              const f = Math.min(1.5, 86 / h, 470 / w)
              draw(states.normal, x + 253 - (w * f) / 2, t + 53 - (h * f) / 2, w * f, h * f)
            }
          }
        }
      }
      save()
    }
  }
  assert.equal(seen.size, 370)
  report.componentChecks = {
    ...json(root + '/components.json'),
    sheets: Object.keys(report.frames).filter((k) => k.startsWith('A03-')),
  }

  // The text boxes below are computed from the same padding exported to the client.
  for (const scene of ['channel', 'isles']) {
    const p = json(root + '/' + scene + '/preview/report.json').preview,
      sea = scene === 'isles'
    for (const tag of ['zh-CN', 'en-GB'])
      for (const scale of [1, 1.5, 2]) {
        const tr = (zh, en) => (tag === 'zh-CN' ? zh : en)
        const place = sea ? tr('雾港', 'Mist Harbor') : tr('里尔', 'Lille')
        const goods = sea ? tr('淡水', 'Water') : tr('粮食', 'Grain')
        const sample = report.scenarios[scene].stocks
        const txt = json(root + '/' + scene + '/' + tag + '.json').texts
        const field = (
          id,
          s,
          text,
          x,
          y,
          w,
          h,
          size = 18,
          ink = ivory,
          align = 'center',
          lines = 1,
        ) => {
          const {
            states,
            padding: [l, t, r, b],
          } = ui[id]
          nine(states[s], x, y, w, h)
          if (text) label(text, x + l, y + t, w - l - r, h - t - b, size, ink, align, lines)
        }
        begin('ledger-' + scene + '-' + tag + '-' + 720 * scale, 1280, 720, scale)
        draw(sea ? 'lobby_scene' : 'scenario_scene', 0, 0, 1280, 720)
        box(0, 0, 1280, 720, '#05091057')
        const c = context()
        c.save()
        c.shadowColor = '#000e'
        c.shadowBlur = 30
        box(80, 66, 1120, 588, '#10141b')
        c.restore()
        nine('modal_frame', 72, 56, 1136, 608)
        // Keep the grain at its native pitch even across a wide ledger.
        c.save()
        c.beginPath()
        c.rect(90, 74, 1100, 572)
        c.clip()
        for (let x = 90; x < 1190; x += 128)
          for (let y = 74; y < 646; y += 128) draw('steel_base', x, y, 128, 128)
        const shade = c.createLinearGradient(0, 74, 0, 646)
        shade.addColorStop(0, '#00050bb0')
        shade.addColorStop(0.27, '#00050b18')
        shade.addColorStop(1, '#00050b96')
        box(90, 74, 1100, 572, shade)
        c.restore()
        nine('title_rail', 110, 78, 1008, 48)
        label(tr('物资调度处', 'Office of Supply'), 340, 84, 600, 36, 25, gold)
        draw('close_button', 1126, 83, 38, 38)
        nine('split_view', 389, 146, 12, 420)
        draw('medal_mount', 90, 60, 84, 84)
        draw('coordination', 106, 75, 52, 52)
        nine('inspector', 108, 152, 256, 400)
        draw('enamel_blue', 177, 190, 120, 120)
        draw('enamel_blue', 0, 0, 256, 64, 177, 310, 120, 30)
        nine('portrait_frame', 167, 180, 140, 170)
        draw('person_silhouette', 177, 190, 120, 150)
        label(tr('值班主任', 'Duty officer'), 120, 361, 232, 40, 22)
        label(tr('临时委员', 'Acting commissioner'), 118, 405, 236, 34, 17, gold)
        flagFrame(p.country, 133, 456, 94, 62)
        label(place, 235, 465, 112, 42, 19)
        field('tabs', 'selected', tr('库存推演', 'Forecast'), 422, 151, 172, 46)
        field('tabs', 'normal', tr('运输记录', 'Shipments'), 599, 151, 164, 46, 17, quiet)
        field('search_field', 'focus', place, 830, 151, 326, 46, 18, ivory, 'left')
        const cols = [422, 812, 926, 1040, 1156]
        const titles = [
          tr('议案选项', 'Proposal'),
          tr('开局', 'Start'),
          tr('第 2 时', 'Hour 2'),
          tr('第 48 时', 'Hour 48'),
        ]
        for (let i = 0; i < 4; i++) {
          field(
            'table_head',
            'normal',
            titles[i],
            cols[i],
            217,
            cols[i + 1] - cols[i],
            42,
            17,
            gold,
          )
        }
        for (const [i, branch] of p.branches.entries()) {
          const y = 261 + i * 72
          const name = tr(branch.option.title, txt[branch.option.key])
          const values = [name, sample[0], sample[1 + 2 * i], sample[2 + 2 * i]]
          nine(i ? 'zebra_row' : 'list_row_selected', 422, y, 734, 70)
          for (let j = 0; j < 4; j++) {
            label(
              String(values[j]),
              cols[j] + 15,
              y + 6,
              cols[j + 1] - cols[j] - 30,
              58,
              j ? 21 : 17,
              j === 3 ? gold : ivory,
              j ? 'right' : 'left',
              j ? 1 : 2,
            )
            if (j) box(cols[j], y + 9, 1, 52, '#ad915c66')
          }
        }
        field(
          'total_row',
          'normal',
          tr(goods + '   /   库存变化', goods + '   /   Net change'),
          422,
          413,
          734,
          48,
          18,
          gold,
          'left',
        )
        const change = sample[2] - sample[0]
        label((change > 0 ? '+' : '') + change, 987, 417, 152, 38, 21, gold, 'right')
        draw('checkbox_selected', 432, 491, 30, 30)
        label(
          tr('仅显示可执行方案', 'Available options only'),
          472,
          486,
          310,
          40,
          17,
          ivory,
          'left',
        )
        field('dropdown', 'normal', tr('按时间排列', 'By time'), 952, 484, 200, 44, 16)
        nine('footer', 108, 571, 1060, 68)
        draw('status_dot_active', 136, 593, 24, 24)
        label(
          tr('本地推演   /   48 小时', 'Local forecast   /   48 hours'),
          172,
          585,
          356,
          40,
          17,
          quiet,
          'left',
        )
        field('secondary_button', 'normal', tr('返回', 'Back'), 742, 583, 170, 44)
        button('selected', tr('查看议案', 'View proposal'), 930, 579, 214, 52)
        for (const l of frame().labels)
          assert.ok(l.x >= 72 && l.x + l.w <= 1208 && l.y >= 56 && l.y + l.h <= 664, l.text)
        save()
      }
  }
}
