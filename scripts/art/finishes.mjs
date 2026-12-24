// Separate A03-8 masters. Only these twelve layers sample the external diffuse.
import { loadImage } from '@napi-rs/canvas'
import { surface, paint, disc } from './metal.mjs'

export function gradient(c, x, y, colors) {
  const g = c.createLinearGradient(0, 0, x, y)
  colors.forEach((color, i) => g.addColorStop(i / (colors.length - 1), color))
  return g
}
export const brass = (c, h) =>
  gradient(c, h * 0.18, h, ['#925523', '#ffe4a1', '#c68f4f', '#7e4c29', '#edc582', '#653919'])
export function rivet(c, x, y, r) {
  disc(c, x, y, r + 0.7, '#100f0d', '#ffffff30', 0.65)
  const g = c.createRadialGradient(x - r * 0.4, y - r * 0.55, 0, x, y, r)
  for (const [p, v] of [
    [0, '#ffefbe'],
    [0.38, '#c69853'],
    [0.84, '#59361b'],
    [1, '#ac7234'],
  ])
    g.addColorStop(p, v)
  disc(c, x, y, r, g)
  paint(
    c,
    'M' + (x - r * 0.55) + ' ' + (y + r * 0.45) + 'l' + r * 1.1 + ' ' + -r * 0.9,
    null,
    '#241408',
    r * 0.24,
  )
}
export async function metalSource() {
  const c = surface(1024, 1024)
  c.drawImage(await loadImage('art/round29/sources/metal.jpg'), 0, 0)
  const rgb = c.getImageData(0, 0, 1024, 1024).data
  const light = (x, y) => rgb[((y & 1023) * 1024 + (x & 1023)) * 4 + 1]
  return (x, y) =>
    light(x, y) - 0.25 * (light(x - 3, y) + light(x + 3, y) + light(x, y - 3) + light(x, y + 3))
}
export function finish(id, w, h, sample) {
  const c = surface(w, h, 2),
    gold = brass(c, h),
    edge = '#36220f'
  const base = {
    steel_base: [29, 34, 40],
    steel_brushed: [60, 66, 70],
    steel_worn: [40, 40, 39],
    steel_inset: [23, 27, 31],
    enamel_blue: [16, 39, 64],
    enamel_red: [87, 28, 26],
  }[id]
  if (base) {
    c.fillStyle = 'rgb(' + base + ')'
    c.fillRect(0, 0, w, h)
    if (id === 'steel_inset') {
      for (let n = 0; n < 12; n++) {
        paint(
          c,
          'M' + n + ' ' + (h - n) + 'V' + n + 'H' + (w - n),
          null,
          'rgba(0,0,0,' + (0.86 - n * 0.07) + ')',
          2,
        )
        paint(
          c,
          'M' + n + ' ' + (h - n) + 'H' + (w - n) + 'V' + n,
          null,
          'rgba(210,217,225,' + (0.22 - n * 0.018) + ')',
          2,
        )
      }
    }
  } else if (id === 'brass_corner') {
    paint(c, 'M3 62V22L22 3H62L54 13H28L13 28V54Z', gold, edge, 1.5)
    paint(c, 'M6 54V24L24 6H54M17 41V29L29 17H41', null, '#ffdc92', 1.5)
    rivet(c, 23, 23, 5)
  } else if (id === 'brass_rivet') {
    for (let i = 0; i < 3; i++) rivet(c, 20 + i * 40, 20, 7 + i * 3.5)
  } else if (id === 'brass_trace') {
    c.save()
    c.translate(96, 20)
    for (const side of [-1, 1]) {
      c.save()
      c.scale(side, 1)
      paint(
        c,
        'M0 -12L12 0L0 12L5 0Z M17 0Q28 -17 46 -8Q28 -9 17 0M17 0Q28 17 46 8Q28 9 17 0M22 0L32 -2L94 0L32 2Z',
        gold,
        edge,
        0.6,
      )
      for (let i = 0; i < 3; i++) {
        c.translate(10, 0)
        paint(c, 'M33 -4Q38 -11 44 -8Q41 -3 33 -4M33 4Q38 11 44 8Q41 3 33 4', gold)
      }
      c.restore()
    }
    c.restore()
    rivet(c, 96, 20, 3)
  } else {
    c.fillStyle = gradient(c, 0, h, [
      '#482714',
      '#d7aa6c',
      '#fff1bd',
      '#b78142',
      '#9b6332',
      '#693e1d',
      '#f0c580',
      '#321905',
    ])
    c.fillRect(0, 0, w, h)
    if (id === 'brass_bevel') paint(c, 'M0 5H144M0 16H144', null, '#422607', 1.8)
    if (id === 'brass_strip') {
      paint(c, 'M0 13H156', null, edge, 7)
      paint(c, 'M0 13H156', null, '#c08c50', 2)
      for (const x of [7, w - 7]) rivet(c, x, h / 2, 4)
    }
  }
  const pixels = c.getImageData(0, 0, w * 2, h * 2),
    a = pixels.data
  // Periodic grain at two frequencies, with a directional pass for brushing.
  for (let y = 0; y < h * 2; y++)
    for (let x = 0; x < w * 2; x++) {
      const i = (y * w * 2 + x) * 4
      const u = x * 4,
        v = y * 4
      const high = sample(u, v),
        low = sample(u + v, 2 * v - u)
      const wave = Math.cos((Math.PI * x) / w)
      let tint = high * 0.32 + low * 0.14
      if (id === 'steel_brushed')
        tint = sample(Math.floor(x / 8) * 32, v) * 0.27 + high * 0.15 + wave * 9
      if (id === 'steel_worn') tint = high * 0.73 + low * 0.34
      if (id.startsWith('enamel'))
        tint = tint * 0.4 + 16 * Math.pow(0.5 + 0.5 * Math.cos((Math.PI * (y + x)) / w), 9)
      a[i] += tint
      a[i + 1] += tint * (id === 'steel_worn' && tint > 10 ? 0.64 : 1)
      a[i + 2] += tint * (id === 'steel_worn' && tint > 10 ? 0.33 : 1)
    }
  c.resetTransform()
  c.putImageData(pixels, 0, 0)
  return c.canvas
}
