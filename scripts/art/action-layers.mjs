// 40 logical pixels. Stamps, raised strokes and enamel inlays are independent layers.
import { Path2D } from '@napi-rs/canvas'
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { surface, paint } from './metal.mjs'

export const outlines = {
  search: 'search',
  zoom_in: 'zoom-in',
  zoom_out: 'zoom-out',
  close: 'x',
  check: 'check',
  plus: 'plus',
  minus: 'minus',
  back: 'arrow-left',
  forward: 'arrow-right',
  up: 'arrow-up',
  down: 'arrow-down',
  first: 'chevron-first',
  last: 'chevron-last',
  edit: 'pencil',
  delete: 'trash-2',
  copy: 'copy',
  paste: 'clipboard-paste',
  undo: 'undo-2',
  redo: 'redo-2',
  refresh: 'refresh-cw',
  filter: 'filter',
  sort: 'arrow-up-down',
  more: 'ellipsis',
  info: 'info',
  help: 'circle-help',
  pin: 'pin',
  unpin: 'pin-off',
  eye: 'eye',
  eye_off: 'eye-off',
  maximize: 'maximize',
  minimize: 'minimize',
  external_link: 'external-link',
}
export const source = (id) =>
  'art/round' + (id === 'zoom_in' ? 27 : 30) + '/sources/' + outlines[id]

// Only the primitive elements in the archived Lucide 0.468.0 files are supported.
function outline(id) {
  const svg = readFileSync(source(id) + '.svg', 'utf8')
  assert.match(svg, /viewBox="0 0 24 24"/)
  // Keep SVG primitives separate. Joining open strokes can bridge unrelated endpoints.
  const paths = []
  for (const [, tag, attrs] of svg.matchAll(/<(\w+) ([^>]+)\/>/g)) {
    let p = new Path2D()
    const a = Object.fromEntries(
      [...attrs.matchAll(/(\w+)="([^"]+)"/g)].map(([, k, v]) => [
        k,
        k === 'd' || k === 'points' ? v : +v,
      ]),
    )
    if (tag === 'circle') {
      p.moveTo(a.cx + a.r, a.cy)
      p.arc(a.cx, a.cy, a.r, 0, Math.PI * 2)
    } else if (tag === 'line') {
      p.moveTo(a.x1, a.y1)
      p.lineTo(a.x2, a.y2)
    } else if (tag === 'rect') p.roundRect(a.x, a.y, a.width, a.height, a.rx)
    else if (tag === 'polygon') p = new Path2D('M' + a.points + 'Z')
    else if (tag === 'path') p = new Path2D(a.d)
    else assert.fail(tag)
    paths.push(p)
  }
  assert.ok(paths.length)
  return paths
}

function circle(x, y, r) {
  const p = new Path2D()
  p.arc(x, y, r, 0, 2 * Math.PI)
  return p
}
export function action(id) {
  const c = surface(40, 40, 10)
  const gradient = (...colors) => {
    const g = c.createLinearGradient(8, 2, 19, 37)
    colors.forEach((v, i) => g.addColorStop(i / (colors.length - 1), v))
    return g
  }
  const gold = gradient('#a06a36', '#fff3bf', '#f1c683', '#b97a3c', '#f9d893', '#a46532')
  const red = gradient('#951f18', '#de6850', '#9f3127', '#5a130f', '#b83d2e')
  const blue = gradient('#101923', '#324559', '#102433', '#26384a')
  const ink = '#201508',
    light = '#fff1c8'
  function offset(x, y, fn) {
    c.save()
    c.translate(x, y)
    fn()
    c.restore()
  }
  function stamp(path, fill = gold, rim = light) {
    offset(0.42, 1, () => paint(c, path, ink, ink, 1.5))
    paint(c, path, fill, ink, 1.55)
    if (fill === blue || fill === red) paint(c, path, null, gold, 1.55)
    offset(-0.17, -0.3, () => paint(c, path, null, rim, 0.62))
  }
  function line(path, w = 2.75, metal = gold) {
    offset(0.32, 0.65, () => paint(c, path, null, ink, w + 1.4))
    paint(c, path, null, ink, w + 1.1)
    paint(c, path, null, metal, w)
    offset(-w * 0.14, -w * 0.22, () =>
      paint(c, path, null, metal === red ? '#ffc3a2' : light, w * 0.25),
    )
  }
  const etch = (d, w = 1.6) => paint(c, d, null, ink, w)
  const ring = (x, y, r, w = 2.6) => line(circle(x, y, r), w)
  const jewel = (x, y, r, m = gold) => stamp(circle(x, y, r), m)
  const face = (x, y, r, alarm = false) => {
    jewel(x, y, r, alarm ? red : blue)
    ring(x, y, r, 2)
    line('M' + x + ' ' + (y - r * 0.63) + 'v' + r * 0.63 + 'l' + r * 0.45 + ' ' + r * 0.23, 1.9)
  }
  const badge = (mark, alarm = false) => {
    jewel(28, 27, 9, alarm ? red : blue)
    line(mark, 2.5)
  }
  const tick = 'M23 27l3.5 3.5L33 23',
    add = 'M28 22v10M23 27h10'
  const sheet = 'M8 4H24L32 12V35H8Z'
  const flag = 'M9 7C18 0 23 14 34 6V22C23 30 18 15 9 23Z'
  const bell = 'M6 29Q11 24 11 17Q11 8 18 7V4H22V7Q29 8 29 17Q29 24 34 29Z'
  const shield = 'M20 3L34 8V19Q33 29 20 36Q7 29 6 19V8Z'
  const tray = 'M5 23V34H35V23M5 26H14L17 30H23L26 26H35'
  const box = 'M5 11L20 4L35 11V28L20 36L5 28Z'
  const warning = 'M28 22V27 M28 32v.1'
  if (outlines[id]) {
    // zoom_in is copied verbatim by the exporter. Match its grip and lens on both siblings.
    const lens = ['search', 'zoom_out'].includes(id)
    const s = lens ? 1.575 : 1.45
    c.translate(lens ? 1 : 20 - 12 * s, lens ? 0.5 : 20 - 12 * s)
    c.scale(s, s)
    const path = outline(id)
    const w = ['close', 'plus', 'minus', 'check', 'up', 'down', 'back', 'forward'].includes(id)
      ? 2.95
      : 2.35
    const stroke = (color, width) => path.forEach((p) => paint(c, p, null, color, width))
    stroke(ink, w + 1.05)
    stroke(gradient24(c), w)
    offset(-0.25, -0.4, () => stroke('#ffedc7', 0.6))
  } else
    switch (id) {
      case 'pause':
        stamp('M9 6H16V34H9Z M24 6H31V34H24Z')
        break
      case 'play':
        stamp('M11 5L34 20L11 35Z')
        break
      case 'speed_low':
      case 'speed_mid':
      case 'speed_high': {
        const n = ['speed_low', 'speed_mid', 'speed_high'].indexOf(id) + 1
        for (let i = 0; i < n; i++)
          offset(20 - n * 5.5 + i * 11, 0, () => stamp('M0 9L10 20L0 31Z'))
        line('M6 35H34', 1.6)
        break
      }
      case 'next_hour':
        face(16, 20, 12)
        line('M29 11L36 20L29 29', 3.2)
        break
      case 'next_day':
        for (let i = 0; i < 8; i++) {
          c.save()
          c.translate(16, 20)
          c.rotate((i * Math.PI) / 4)
          line('M0 -10V-13', 2)
          c.restore()
        }
        jewel(16, 20, 7)
        line('M29 11L36 20L29 29', 3.2)
        break
      case 'calendar':
        stamp('M5 8H35V34H5Z', blue)
        line('M6 14H34M12 4V10M28 4V10')
        for (const x of [12, 20, 28])
          for (const y of [20, 28]) paint(c, 'M' + (x - 2) + ' ' + (y - 2) + 'h4v4h-4Z', gold)
        break
      case 'home_map':
        stamp(
          'M4 15L20 5L36 15Z M7 18H33V20H7ZM8 21H12V31H8ZM18 21H22V31H18ZM28 21H32V31H28ZM4 32H36V35H4Z',
        )
        jewel(20, 11, 1.7, blue)
        break
      case 'center':
        ring(20, 20, 12)
        line('M20 4V13M20 27V36M4 20H13M27 20H36', 2)
        jewel(20, 20, 2.5)
        break
      case 'pan':
        line('M20 4V36M4 20H36M15 9L20 4L25 9M15 31L20 36L25 31M9 15L4 20L9 25M31 15L36 20L31 25')
        break
      case 'reset_view':
        line('M8 12A14 14 0 1 1 7 26M6 5V14H15')
        stamp('M15 27L23 12L25 28L20 24Z')
        break
      case 'layers':
        line('M4 27L20 35L36 27M4 20L20 28L36 20')
        stamp('M3 13L20 4L37 13L20 22Z')
        break
      case 'terrain':
        stamp('M3 32L13 13L18 19L25 7L37 32Z')
        etch('M9 22L13 20L16 23L18 19M19 18L23 16L26 20L30 17M12 32L19 20')
        break
      case 'political':
        line('M8 6V35M4 35H14')
        stamp(flag)
        etch('M12 10Q18 7 23 12T31 12')
        break
      case 'operations':
        for (const side of [1, -1]) {
          c.save()
          c.translate(20, 20)
          c.scale(side, 1)
          stamp('M-14 -15L-7 -13L9 6L6 9L-13 -8Z')
          line('M4 11L11 4M8 8L14 14', 2.8)
          c.restore()
        }
        break
      case 'transport':
        line('M6 35L15 5M34 35L25 5M5 29H35M8 21H32M11 14H29M13 8H27', 2.6)
        break
      case 'resources':
        stamp('M4 30L10 19H21L25 30Z M21 30L25 19H32L37 30Z M12 18L17 8H25L30 18Z')
        etch('M16 29L19 21M24 17L21 10M31 29L29 21')
        break
      case 'population':
        for (const x of [9, 31]) {
          jewel(x, 15, 4)
          offset(x, 0, () => stamp('M-6 31V27Q0 15 6 27V31Z'))
        }
        jewel(20, 12, 6)
        stamp('M10 34V30Q10 21 20 21T30 30V34Z')
        break
      case 'fog':
        stamp('M7 22C0 20 2 11 10 12C12 2 25 2 27 12C36 8 41 22 32 22Z', blue)
        line('M4 22H27M13 28H36M7 34H26', 2.3)
        break
      default:
        dossier(id)
    }
  function dossier(key) {
    switch (key) {
      case 'profile':
      case 'profile_new':
      case 'profile_copy':
      case 'profile_apply':
        stamp('M6 5H30V34H6Z', blue)
        line('M10 12H26M10 20H24M10 28H19', 1.7)
        for (const [x, y] of [
          [15, 12],
          [21, 20],
          [13, 28],
        ])
          jewel(x, y, 2.5)
        if (key === 'profile_new') badge(add)
        if (key === 'profile_apply') badge(tick)
        if (key === 'profile_copy') {
          stamp('M20 17H31V30H20Z')
          stamp('M25 22H36V35H25Z', blue)
        }
        break
      case 'scenario':
        stamp('M4 8Q13 4 20 10Q27 4 36 8V32Q27 28 20 34Q13 28 4 32Z')
        etch('M20 10V34M8 14L16 15M8 20L16 21M24 15L32 14M24 21L32 20')
        break
      case 'country':
        stamp(shield, blue)
        stamp('M20 6L31 10V19Q30 27 20 32Z')
        line('M10 16H30', 2)
        break
      case 'new_game':
        line('M8 6V35M4 35H14')
        stamp(flag)
        badge(add)
        break
      case 'continue_game':
        line('M9 12A14 14 0 1 1 7 26M6 5V14H15')
        stamp('M16 13L27 20L16 27Z')
        break
      case 'save':
      case 'load':
        line(tray, 2.6)
        line(key === 'save' ? 'M20 5V22M12 14L20 22L28 14' : 'M20 22V5M12 13L20 5L28 13', 3.6)
        break
      case 'autosave':
      case 'save_as':
        stamp('M5 5H25L32 12V34H5Z', blue)
        stamp('M10 5H24V15H10ZM10 22H26V34H10Z')
        etch('M20 8V12M14 27H21')
        if (key === 'autosave') face(28, 27, 8.5)
        else badge(add)
        break
      case 'backup':
      case 'restore':
        stamp('M7 14H33V34H7Z', blue)
        stamp('M4 7H36V15H4Z M15 19H25V23H15Z')
        if (key === 'restore') line('M17 26H30Q36 26 36 31Q36 35 30 35H24M22 21L17 26L22 31', 2.7)
        break
      case 'mod':
      case 'enable':
      case 'disable':
      case 'missing':
        stamp(box, blue)
        line('M6 11L20 18L34 11M20 18V34M13 8L27 15', 2)
        if (key === 'enable') badge(tick)
        if (key === 'disable') badge('M23 27H33', true)
        if (key === 'missing') badge('M24 24C25 19 35 22 29 26L28 28M28 32v.1', true)
        break
      case 'dependency':
        line('M20 12V20M9 27V20H31V27', 2.2)
        stamp('M15 4H25V13H15ZM4 26H14V35H4ZM26 26H36V35H26Z')
        break
      case 'conflict':
        line('M4 12H14L26 28H36M4 28H14L26 12H36M31 7L36 12L31 17M31 23L36 28L31 33')
        stamp('M22 4L14 21H20L17 36L27 17H21Z', red)
        break
      case 'version':
        line('M11 9V30M11 22Q28 21 28 10')
        jewel(11, 8, 4)
        jewel(28, 9, 4)
        jewel(11, 31, 4)
        break
      case 'mismatch':
        stamp('M4 5H17V33H4ZM23 8H36V36H23Z', blue)
        line('M9 16H31M9 24H31', 2.5)
        line('M25 10L15 30', 3.6, red)
        break
      case 'lock_file':
        stamp(sheet, blue)
        line('M24 4V12H32M14 22V18A6 6 0 0 1 26 18V22', 2)
        stamp('M11 21H29V32H11Z')
        etch('M20 25V29', 2.6)
        break
      case 'offline':
        stamp('M6 8H34V33H6Z', blue)
        jewel(26, 15, 3)
        line('M7 28L15 19L26 31M5 4L35 36', 2.8)
        break
      default:
        dispatch(key)
    }
  }
  function dispatch(key) {
    switch (key) {
      case 'alert':
        stamp('M20 4L37 34H3Z', red)
        line('M20 14V23M20 29v.15', 3.6)
        break
      case 'notice':
        jewel(20, 31, 4)
        stamp(bell)
        etch('M15 17Q15 12 19 11')
        break
      case 'inbox':
        stamp('M4 25L10 8H30L36 25V34H4Z', blue)
        line('M5 24H14L17 28H23L26 24H35M13 14H27M11 19H29', 2.2)
        break
      case 'dispatch_log':
        stamp('M6 5H31V35H6Z', blue)
        line('M11 11H25M11 17H21M11 23H16M11 29H15', 1.9)
        face(27, 26, 9)
        break
      case 'accepted':
      case 'rejected':
        stamp(shield, key === 'accepted' ? blue : red)
        line(key === 'accepted' ? 'M12 19L18 25L28 13' : 'M14 13L26 25M14 25L26 13', 3.5)
        break
      case 'pending':
        line('M8 5H32M8 35H32')
        stamp('M11 8H29Q29 15 22 20Q29 25 29 32H11Q11 25 18 20Q11 15 11 8Z', blue)
        paint(c, 'M14 12H26L20 18ZM14 31L20 25L26 31Z', gold)
        break
      case 'resolved':
        stamp('M6 7H30V35H6Z', blue)
        stamp('M13 4H23V10H13Z')
        line('M11 16H23M11 22H17M11 28H15', 1.8)
        badge(tick)
        break
      case 'timeout':
        face(17, 19, 13)
        badge('M24 23L32 31M24 31L32 23', true)
        break
      case 'deadline':
        line('M9 8L5 13M26 5L31 9M9 29L5 34M28 30L31 34', 3.8)
        face(18, 20, 12)
        badge(warning, true)
        break
      case 'shortage':
        stamp('M4 7H31V33H4Z')
        etch('M8 11H27V29H8ZM8 29L27 11', 2.3)
        badge(warning, true)
        break
      case 'deficit':
        for (const y of [26, 20, 14]) offset(0, y, () => stamp('M4 0Q14 -5 24 0V6Q14 11 4 6Z'))
        line('M22 5L33 25M24 22L33 25L36 16', 3.6, red)
        break
      case 'damage':
        stamp('M4 34V10H10V21L20 14V21L34 12V34Z', blue)
        stamp('M22 4L14 22H20L17 35L28 17H21Z', red)
        break
      case 'cut':
        line('M5 34L9 23M12 15L16 5M35 34L31 23M28 15L24 5M4 29H36M11 10H29', 2.7)
        line('M5 22L35 16', 3.8, red)
        break
      case 'threat':
        stamp('M3 20Q20 -2 37 20Q20 42 3 20Z', red)
        jewel(20, 20, 7, blue)
        line('M20 4V16M20 24V36M4 20H13M27 20H36', 2)
        break
      case 'victory':
        line('M11 9H4Q4 22 15 22M29 9H36Q36 22 25 22M20 24V32M12 34H28')
        stamp('M10 6H30Q30 25 20 26Q10 25 10 6Z')
        etch('M14 10Q14 17 17 19')
        break
      case 'defeat':
        stamp('M6 8L18 4L14 18L19 19L14 32Q5 26 6 8Z', blue)
        stamp('M23 4L34 8Q34 30 19 36L25 16H19Z', red)
        break
      case 'report':
        stamp(sheet, blue)
        line('M24 4V12H32M13 12H19M14 29V24M20 29V17M26 29V21', 2.6)
        break
      case 'acknowledge':
        stamp('M4 9H34V31H4Z')
        etch('M5 11L19 22L33 11M5 30L14 20M24 20L33 30')
        badge(tick)
        break
      case 'snooze':
        jewel(20, 31, 4)
        stamp(bell)
        face(28, 27, 8.5)
        break
      default:
        assert.fail(key)
    }
  }
  const out = surface(80, 80)
  out.drawImage(c.canvas, 0, 0, 80, 80)
  return out.canvas
}

function gradient24(c) {
  const g = c.createLinearGradient(0, 0, 5.06, 23)
  ;['#ab6f32', '#fff6c8', '#ecbc77', '#a16a38', '#ffdb8d', '#754124'].forEach((v, i) =>
    g.addColorStop(i / 5, v),
  )
  return g
}
