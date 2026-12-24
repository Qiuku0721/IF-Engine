// Editable A03-1 through A03-7 layers, rendered at twice the design resolution.
import { surface, paint, disc, panel, bust } from './metal.mjs'
import { gradient, brass, rivet } from './finishes.mjs'

export function component(id, w, h, state) {
  if (id === 'person_silhouette') return bust()
  if (id === 'action_button') return panel(w, h, state)
  if (id === 'agenda_frame' || id === 'flag_frame')
    return panel(w, h, id === 'flag_frame' ? 'flag' : 'frame')
  const c = surface(w, h, 2),
    x = w / 2,
    y = h / 2,
    m = brass(c, h)
  const selected = state === 'selected',
    down = state === 'pressed',
    hot = state === 'hover'
  const focus = state === 'focus',
    off = state === 'disabled'
  const dark = '#090c10',
    light = '#ffe1a2',
    amber = '#f7b94e',
    red = '#df8064'
  const line = (d, color = m, width = 1.5) => paint(c, d, null, color, width)
  const path = (d, fill = m, edge = '#201509', width = 1) => paint(c, d, fill, edge, width)
  const bar = (l, t, r, b, color, width) =>
    line('M' + l + ' ' + t + 'L' + r + ' ' + b, color, width)
  const rule = (t, p = 9, color = m, width = 1) => bar(p, t, w - p, t, color, width)
  const dot = (a, b, r, f = m, e = dark, n = 1) => disc(c, a, b, r, f, e, n)
  const has = (ids) => ids.split(' ').includes(id)
  const danger = has('danger_button warning_band error_dialog diff_row unread')
  const blue = has(
    'seat_card region_card layer_tray side_tab tabs inspector title_rail table_head chat_bubble',
  )
  const inset = has(
    'text_field search_field number_field note_field slider_track scroll_track progress capacity meter',
  )
  const round = has(
    'close_button radio_button medal_mount slider_knob compass status_dot ready_light sync_meter',
  )
  const bare = has(
    'split_view tree_branch caret text_selection range_fill map_cursor target_ring unread scale owner_mark ping_bar link brass_trace',
  )
  const frame = has('flag_frame portrait_frame image_frame minimap viewport group_box')
  const ledger = has('table_cell list_row zebra_row total_row table_head diff_row')
  const radius = Math.min(x, y) - 2.5
  const base = danger
    ? ['#6d3128', '#481f1d', '#2a1214', '#4a211e']
    : blue
      ? ['#30485f', '#172b3d', '#0b1828', '#192c3b']
      : inset
        ? ['#05080a', '#10161b', '#18222b', '#252e36']
        : ledger
          ? ['#242d34', '#182026', '#141c22', '#172027']
          : ['#353b41', '#1a2129', '#11171d', '#1e252a']
  const face = gradient(
    c,
    0,
    h,
    down
      ? ['#070a0d', '#11171b', '#514131']
      : selected && !danger
        ? ['#796038', '#3f3528', '#231f18', '#46331c']
        : hot && !danger
          ? ['#65573f', '#343331', '#1d2529', '#423627']
          : base,
  )
  const rim = off
    ? '#616469'
    : selected
      ? '#ffd075'
      : hot
        ? '#ffe5ad'
        : danger
          ? '#d28b61'
          : ledger
            ? '#735e40'
            : m
  const cut = (n) => {
    const b = Math.max(
      0,
      Math.min(ledger ? 1 : has('tabs menu_item') ? 9 : 6, x - n - 1, y - n - 1),
    )
    return (
      'M' +
      (n + b) +
      ' ' +
      n +
      'H' +
      (w - n - b) +
      'l' +
      b +
      ' ' +
      b +
      'V' +
      (h - n - b) +
      'l-' +
      b +
      ' ' +
      b +
      'H' +
      (n + b) +
      'l-' +
      b +
      ' -' +
      b +
      'V' +
      (n + b) +
      'Z'
    )
  }
  function border(n, fill, edge, width) {
    if (round) dot(x, y, Math.min(x, y) - n, fill, edge, width)
    else path(cut(n), fill, edge, width)
  }
  function arrow(a, b, angle, r = 5) {
    c.save()
    c.translate(a, b)
    c.rotate(angle)
    path('M-' + r + ' -' + r + ' L' + r + ' 0 L-' + r + ' ' + r + 'Z', light)
    c.restore()
  }
  function alert(a, b) {
    path('M' + a + ' ' + (b - 11) + 'l12 21h-24Z', light, '#552014')
    bar(a, b - 3, a, b + 2, '#641c14', 2.5)
    dot(a, b + 6, 1.35, '#641c14', null)
  }
  function studs(a = 11, b = a) {
    for (const px of [a, w - a]) for (const py of [b, h - b]) rivet(c, px, py, 2.5)
  }
  if (!bare) {
    border(1.5, dark, '#06070a', 2)
    border(2.8, face, rim, selected ? 2.8 : hot ? 2 : 1.1)
    if (!ledger) border(4.5, null, down ? '#000' : '#000a', 1.4)
    if (!ledger && radius > 10) border(5.5, null, selected ? '#ffeda5' : '#ffffff26', 0.85)
    if (hot) border(4, null, '#ffdb8655', 2)
    if (selected) border(5.5, null, light, 1.3)
    if (frame) {
      const p = { portrait_frame: 10, image_frame: 6, minimap: 10, viewport: 4, group_box: 10 }[id]
      c.clearRect(p, p, w - 2 * p, h - 2 * p)
      if (id !== 'viewport') border(p - 1, null, m, 1)
    }
  }
  c.save()
  if (down) c.translate(0, 1)
  switch (id) {
    case 'modal_frame':
      studs(13)
      border(9, null, m, 0.9)
      break
    case 'sidebar':
      studs(10)
      rule(14, 16)
      rule(h - 14, 16)
      break
    case 'inspector':
      rule(24)
      rule(21, 14, '#f8da9444')
      studs(11)
      break
    case 'resource_bar':
      rule(h - 5, 10, '#d6a669', 1.3)
      studs(9)
      break
    case 'clock_mount':
      for (const a of [10, w - 10]) bar(a, 10, a, h - 10, m, 3)
      break
    case 'title_rail':
      for (const a of [22, w - 22]) {
        path('M' + a + ' 11l11 10-11 10-11 -10Z')
        rivet(c, a, y, 4)
      }
      break
    case 'medal_mount':
      dot(x, y, 30, '#0a1520', m, 2)
      dot(x, y, 27, null, '#ffffff44')
      break
    case 'portrait_frame':
    case 'minimap':
      studs(8)
      break
    case 'viewport':
      border(2.7, null, selected ? '#fff9ce' : '#efba5a', 2)
      break
    case 'footer':
      rule(7, 12, m, 1.5)
      studs(12)
      break
    case 'split_view':
      bar(x, 2, x, h - 2, dark, 6)
      bar(x, 2, x, h - 2, m, 2)
      rivet(c, x, 8, 4)
      rivet(c, x, h - 8, 4)
      break
    case 'drawer':
      bar(17, 10, 17, h - 10)
      studs(10)
      break
    case 'floating_bar':
      for (const a of [9, w - 9]) rivet(c, a, y, 3)
      break
    case 'danger_button':
    case 'warning_band':
    case 'diff_row':
      alert(19, y)
      if (id === 'warning_band') line('M172 12l9 12-9 12M179 12l9 12-9 12', light, 2)
      break
    case 'close_button':
      line('M12 12L26 26M12 26L26 12', light, 2.5)
      break
    case 'radio_button':
      dot(x, y, 7, selected ? light : dark, m)
      break
    case 'checkbox':
      if (selected) line('M8 15L13 21L23 9', light, 3)
      else path('M8 8H22V22H8Z', dark, '#514533')
      break
    case 'toggle':
      bar(14, y, w - 14, y, dark, 13)
      bar(14, y, w - 14, y, selected ? '#b9873b' : '#29343e', 8)
      dot(selected ? w - 16 : 16, y, 10, m, dark, 1.5)
      break
    case 'tabs':
      rule(h - 5, 9, selected ? light : m, 3)
      break
    case 'side_tab':
      bar(6, 9, 6, h - 9, selected ? light : m, 3)
      break
    case 'segment':
      for (const a of [7, w - 7]) bar(a, 7, a, h - 7, '#eec89077', 1)
      break
    case 'expand':
      arrow(x, y, selected ? Math.PI / 2 : 0, 6)
      break
    case 'stepper':
      arrow(x, 14, -Math.PI / 2)
      arrow(x, 34, Math.PI / 2)
      rule(y)
      break
    case 'split_button':
      bar(w - 36, 6, w - 36, h - 6)
      arrow(w - 19, y, Math.PI / 2)
      break
    case 'dropdown':
      arrow(w - 18, y, selected ? -Math.PI / 2 : Math.PI / 2)
      break
    case 'link':
      rule(h - 5, 5, selected ? light : rim, hot ? 3 : 1.4)
      if (selected) rule(h - 2, 6)
      break
    case 'hold_button':
      rule(h - 10, 14, dark, 6)
      rule(h - 10, 15, '#90693e', 1)
      break
    case 'pin_button':
      path('M11 9H25L22 12V18L26 21H19L18 29L16 21H10L14 18V12Z', light)
      break
    case 'page_turn':
      line('M13 12L24 22L13 32', light, 3)
      break
    case 'menu_item':
      arrow(14, y, 0, 4)
      arrow(w - 14, y, Math.PI, 4)
      break
    case 'list_row':
      bar(6, 7, 6, h - 7, m, 2)
      break
    case 'table_head':
      rule(h - 6, 5, m, 2)
      break
    case 'table_cell':
      bar(w - 5, 5, w - 5, h - 5, '#94815a', 1)
      break
    case 'total_row':
      rule(5, 7, light)
      rule(8, 7)
      break
    case 'zebra_row':
      border(4, '#81a3be1a', null, 0)
      break
    case 'tree_branch':
      line('M8 0V48M8 24H32', dark, 4)
      line('M8 0V48M8 24H32', m)
      break
    case 'tree_node':
      arrow(17, y, selected ? Math.PI / 2 : 0)
      bar(28, 6, 28, h - 6)
      break
    case 'sort_handle':
      arrow(x, 12, -Math.PI / 2, 4)
      arrow(x, 22, Math.PI / 2, 4)
      break
    case 'scroll_track':
      bar(x, 8, x, h - 8, '#04070b', 4)
      break
    case 'scroll_thumb':
      for (let i = -1; i <= 1; i++) rule(y + i * 4, 4, light, 1.5)
      break
    case 'page_bar':
      studs(10)
      rule(7, 15)
      break
    case 'column_grip':
      for (const a of [6, 10]) bar(a, 9, a, h - 9, m, 1.5)
      break
    case 'row_grip':
      for (const t of [11, 16, 21]) rule(t, 8, light, 1.6)
      break
    case 'empty_list':
      line('M72 35L82 16H110L120 35V44H72ZM72 35H89L91 39H101L103 35H120')
      break
    case 'search_field':
      dot(18, 19, 8, dark, light, 2)
      line('M24 25L31 32', light, 3)
      break
    case 'text_field':
      rule(h - 8, 10, '#968765')
      break
    case 'number_field':
      bar(w - 27, 6, w - 27, h - 6)
      arrow(w - 16, 14, -Math.PI / 2, 4)
      arrow(w - 16, 30, Math.PI / 2, 4)
      break
    case 'note_field':
      line('M149 79L157 71M144 79L157 66')
      break
    case 'caret':
      line('M1 1H5M3 1V25M1 25H5', light, 1.6)
      break
    case 'text_selection':
      path(cut(1), '#558abe99', '#a2c2dc')
      break
    case 'filter_chip':
      line('M108 14L118 24M108 24L118 14', light, 2)
      break
    case 'option_list':
      rule(8, 12, m, 2)
      break
    case 'slider_track':
      rule(y, 8, dark, 4)
      rule(y + 2, 8, '#e7ddbe55')
      break
    case 'slider_knob':
      dot(x, y, 9, m)
      bar(x, 8, x, 23, dark, 2)
      break
    case 'range_fill':
      path(cut(0.6), m, dark)
      rule(3, 5, light)
      break
    case 'date_picker':
      arrow(16, y, Math.PI)
      arrow(w - 16, y, 0)
      rule(8, 24)
      break
    case 'tooltip':
      rule(7, 13, '#c9a670')
      break
    case 'toast':
      path('M21 12L31 27L21 42L11 27Z')
      dot(21, 27, 4, dark)
      break
    case 'confirm_dialog':
      rule(31)
      studs(12)
      line('M12 14L19 21L30 10', light, 2.5)
      break
    case 'error_dialog':
      rule(32)
      alert(21, 17)
      break
    case 'progress':
      rule(y, 6, '#05080d', 7)
      break
    case 'capacity':
    case 'meter':
    case 'scale': {
      const t = id === 'scale' ? 19 : 5
      const n = id === 'meter' ? 8 : 20
      bar(5, t, w - 5, t, m, 2)
      for (let i = 0; i <= n; i++) {
        const a = 5 + ((w - 10) * i) / n
        bar(a, t, a, t + (id === 'scale' ? -1 : 1) * (i % (n / 4) === 0 ? 9 : 4), light, 1)
      }
      if (id === 'meter') arrow(x, h - 7, -Math.PI / 2, 4)
      break
    }
    case 'status_dot':
    case 'ready_light': {
      const ink = { active: '#8adcbb', warning: amber, offline: red, ready: '#86d4a0', lost: red }[
        state
      ]
      dot(x, y, radius - 3, ink || '#30363d', dark)
      if (state === 'ready') line('M10 16L14 20L22 11', dark, 2.7)
      if (state === 'lost' || state === 'offline') bar(x - 4, y + 4, x + 4, y - 4, dark, 2.5)
      if (state === 'warning') bar(x, y - 3, x, y + 3, dark, 2.5)
      if (state === 'active') dot(x, y, 2, light)
      break
    }
    case 'badge':
      border(5, '#692821', m, 1)
      break
    case 'key_cap':
      rule(h - 6, 7, m, 3)
      break
    case 'unread':
      path('M2 2H28V28Z', '#942e1f', light)
      dot(20, 10, 3, light)
      break
    case 'reason_box':
      dot(18, y, 9, dark, m, 2)
      bar(12, y + 6, 24, y - 6, light, 2)
      break
    case 'compass':
    case 'sync_meter':
    case 'target_ring': {
      const r = radius - 5
      dot(x, y, r, id === 'target_ring' ? null : '#0d1d2b', dark, 4)
      dot(x, y, r, null, selected ? light : m, 2)
      dot(x, y, r - 4, null, '#e3c996bb', 1)
      c.translate(x, y)
      const n = id === 'sync_meter' ? 12 : id === 'compass' ? 32 : 4
      for (let i = 0; i < n; i++) {
        const len = i % (n / 4) === 0 ? 9 : 4
        const lit = state === 'complete' || (state === 'busy' && i < 3)
        bar(
          0,
          -r - 4,
          0,
          -r + len,
          lit ? '#ffedaa' : state === 'lost' ? red : id === 'sync_meter' ? '#626769' : light,
          n === 32 ? 1 : 3,
        )
        c.rotate((2 * Math.PI) / n)
      }
      if (state === 'lost') line('M-7 -7L7 7M-7 7L7 -7', red, 3)
      if (state === 'complete') line('M-11 0L-3 8L10 -8', light, 3)
      break
    }
    case 'zoom_rail':
      arrow(x, 14, -Math.PI / 2)
      arrow(x, h - 14, Math.PI / 2)
      bar(x, 24, x, h - 24, dark, 6)
      for (let i = 0; i <= 8; i++) rule(24 + i * 10, i % 2 === 0 ? 8 : 12)
      break
    case 'layer_tray':
      studs(10)
      rule(h - 6, 14)
      break
    case 'place_label':
      rule(h - 5, 13, m)
      break
    case 'unit_stack':
      border(8, face, m, 1.3)
      bar(12, 12, 12, h - 13)
      break
    case 'route_tip':
      line('M17 16L24 32L15 46', light, 2)
      dot(17, 16, 4)
      dot(15, 46, 4)
      break
    case 'region_card':
      rule(29)
      studs(10)
      rule(h - 9, 15)
      break
    case 'map_cursor':
      path('M3 2L32 26L19 27L25 38L18 42L12 29L3 37Z', selected ? amber : hot ? light : m, dark, 2)
      line('M6 29V8L25 23', light, 1.5)
      break
    case 'seat_card':
      studs(9)
      bar(6, 16, 6, h - 16, selected ? light : m, 3)
      break
    case 'owner_mark':
      path('M3 9L12 18L20 5L28 18L37 9L32 31H8Z')
      bar(9, 34, 31, 34, m, 3)
      rivet(c, 20, 22, 4)
      break
    case 'ping_bar': {
      const n = { normal: 0, low: 4, medium: 3, high: 1, lost: 0 }[state]
      for (let i = 0; i < 4; i++)
        path(
          'M' + (4 + 10 * i) + ' 30v-' + (7 + i * 6) + 'h7V30Z',
          i < n ? (n === 1 ? red : n === 3 ? amber : m) : '#383e45',
        )
      if (state === 'lost') line('M7 5L41 30', red, 3)
      break
    }
    case 'chat_bubble':
      path('M1 51L14 36V51Z', '#203648', m)
      break
    case 'reconnect_box':
      rule(35)
      line('M32 20A11 11 0 1 1 26 10', light, 2)
      arrow(28, 12, 0.8, 4)
      break
  }
  c.restore()
  if (id === 'target_ring' && hot) dot(x, y, radius - 3, null, light, 2)
  if (focus) {
    c.setLineDash([4, 3])
    border(6, null, light, 1.6)
    c.setLineDash([])
  }
  if (off) {
    c.globalCompositeOperation = 'source-atop'
    c.fillStyle = '#16191d99'
    c.fillRect(0, 0, w, h)
  }
  // Subtle steel grain on solid surfaces only. Keep apertures and outer alpha intact.
  const p = c.getImageData(0, 0, 2 * w, 2 * h)
  let seed = 78253
  for (let i = 0; i < p.data.length; i += 4) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    const v = (seed / 4294967296 - 0.5) * (off ? 6 : 22)
    for (let j = i; j < i + 3; j++) p.data[j] += v
  }
  c.resetTransform()
  c.putImageData(p, 0, 0)
  return c.canvas
}
