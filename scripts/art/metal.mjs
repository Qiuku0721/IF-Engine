// The paths are the editable masters. Keep text, country marks and ranks out of them.
import { createCanvas, Path2D, loadImage } from '@napi-rs/canvas'
import { readFileSync } from 'node:fs'

export function surface(w, h, scale = 1) {
  const c = createCanvas(w * scale, h * scale).getContext('2d')
  c.scale(scale, scale)
  c.imageSmoothingQuality = 'high'
  c.lineJoin = c.lineCap = 'round'
  return c
}
export function paint(c, d, fill, edge, width = 1) {
  const path = typeof d === 'string' ? new Path2D(d) : d
  if (fill) {
    c.fillStyle = fill
    c.fill(path)
  }
  if (edge) {
    c.strokeStyle = edge
    c.lineWidth = width
    c.stroke(path)
  }
}
export function disc(c, x, y, r, fill, edge, width) {
  const p = new Path2D()
  p.arc(x, y, r, 0, 2 * Math.PI)
  paint(c, p, fill, edge, width)
}
function grad(c, w, h, colors) {
  const g = c.createLinearGradient(0, 0, w, h)
  colors.forEach((color, i) => g.addColorStop(i / (colors.length - 1), color))
  return g
}
const dark = '#261807',
  bright = '#ffe5a5'
function gold(c, h = 80) {
  return grad(c, h * 0.22, h, ['#ab6f32', '#fff6c8', '#ecbc77', '#a16a38', '#ffdb8d', '#754124'])
}
function grit(c, strength) {
  let seed = 294273
  const p = c.getImageData(0, 0, c.canvas.width, c.canvas.height)
  for (let i = 0; i < p.data.length; i += 4) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    const v = (seed / 4294967296 - 0.5) * strength
    for (let j = i; j < i + 3; j++) p.data[j] += v
  }
  c.save()
  c.resetTransform()
  c.putImageData(p, 0, 0)
  c.restore()
}
export const styles = ['normal', 'hover', 'pressed', 'selected', 'disabled', 'focus']
export function panel(w, h, mode) {
  const c = surface(w, h, 2)
  const warm = ['selected', 'hover'].includes(mode),
    off = mode === 'disabled'
  const rim = off ? '#605e56' : warm ? '#ffcd74' : gold(c, h)
  const colors = {
    selected: ['#866031', '#4c371e', '#251e15', '#49331c'],
    hover: ['#665238', '#39342d', '#231f1c', '#34291d'],
    pressed: ['#0b0e10', '#251f19', '#433326'],
    blue: ['#285077', '#112641', '#091729'],
  }
  const plate = grad(c, 0, h, colors[mode] || ['#353b42', '#191e24', '#11161c', '#22282c'])
  function cut(n, b) {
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
  paint(c, cut(2, 10), '#06080a', '#050608', 3)
  paint(c, cut(4, 9), plate, rim, warm ? 3 : 1.8)
  paint(c, cut(7, 8), null, '#060709', 2)
  paint(c, cut(9, 7), null, warm ? '#fff0af' : '#ffffff30', 1)
  if (mode === 'focus') {
    c.setLineDash([6, 4])
    paint(c, cut(12, 6), null, bright, 2)
    c.setLineDash([])
  }
  if (mode === 'frame' || mode === 'flag') {
    for (const x of [14, w - 14])
      for (const y of [14, h - 14]) {
        disc(c, x, y, 3.8, dark, rim, 1.2)
        disc(c, x - 0.7, y - 0.7, 1.6, bright)
      }
  }
  if (mode === 'flag') c.clearRect(18, 14, w - 36, h - 28)
  if (off) {
    c.globalCompositeOperation = 'source-atop'
    c.fillStyle = '#1114198a'
    c.fillRect(0, 0, w, h)
  }
  grit(c, 24)
  return c.canvas
}
export function crest() {
  const c = surface(256, 256, 2),
    metal = gold(c, 242)
  disc(c, 128, 124, 82, '#0b1219', dark, 6)
  disc(c, 128, 124, 79, grad(c, 98, 212, ['#344859', '#0a1827', '#152633']), metal, 5)
  disc(c, 128, 124, 70, null, metal, 1.3)
  for (const side of [-1, 1]) {
    c.save()
    c.translate(128, 124)
    c.scale(side, 1)
    paint(c, 'M-24 115Q143 70 80 -63', null, metal, 4)
    for (let i = 0; i < 10; i++) {
      c.save()
      c.rotate(1.34 - i * 0.208)
      c.translate(99, 0)
      paint(c, 'M0 10Q-7 -9 20 -33Q22 -6 0 10Z', metal, dark, 1)
      paint(c, 'M0 8L15 -24', null, '#865322', 1.3)
      c.restore()
    }
    c.restore()
  }
  for (let i = 0; i < 8; i++) {
    c.save()
    c.translate(128, 124)
    c.rotate((i * Math.PI) / 4)
    const r = i % 2 === 0 ? 66 : 39
    paint(c, 'M-12 0L0 -' + r + 'L12 0Z', bright, dark, 2)
    paint(c, 'M0 0L0 -' + r + 'L12 0Z', '#b3773d')
    c.restore()
  }
  disc(c, 128, 124, 15, '#121e28', metal, 4)
  disc(c, 128, 124, 6, metal)
  grit(c, 15)
  return c.canvas
}
function icon(id) {
  const c = surface(80, 80, 5),
    m = gold(c)
  const relief = (d, f = m) => paint(c, d, f, dark, 1.5)
  if (id === 'zoom_in') {
    // Lucide 0.468.0 / Feather, original outline and accompanying licenses in sources.
    const svg = readFileSync('art/round27/sources/zoom-in.svg', 'utf8')
    const p = new Path2D()
    for (const [, tag, attrs] of svg.matchAll(/<(circle|line) ([^>]+)\/>/g)) {
      const a = Object.fromEntries(
        [...attrs.matchAll(/(\w+)="([\d.]+)"/g)].map(([, k, v]) => [k, +v]),
      )
      if (tag === 'circle') p.arc(a.cx, a.cy, a.r, 0, 2 * Math.PI)
      else {
        p.moveTo(a.x1, a.y1)
        p.lineTo(a.x2, a.y2)
      }
    }
    c.translate(2, 1)
    c.scale(3.15, 3.15)
    paint(c, p, null, dark, 3.4)
    paint(c, p, null, gold(c, 23), 2.35)
    c.translate(-0.25, -0.4)
    paint(c, p, null, '#ffedc7', 0.6)
  } else if (id === 'grain_crate') {
    relief('M5 24L46 9L75 20L34 37Z', '#efc580')
    relief('M5 24L34 37V72L5 58Z', '#b37a41')
    relief('M34 37L75 20V55L34 72Z', '#85532a')
    for (let i = 1; i < 5; i++)
      paint(c, 'M5 ' + (24 + i * 7) + 'l29 13l41 -17', null, '#40250f', 1.6)
    for (const dx of [0, 27]) {
      c.save()
      c.translate(dx, -dx * 0.4)
      relief('M10 23L15 21L45 33V67L39 70V36Z')
      c.restore()
    }
    relief('M6 24L10 26V60L6 58ZM29 35L34 37V72L29 70Z')
    for (let i = 0; i < 3; i++)
      paint(c, 'M' + (12 + i * 7) + ' ' + (27 + i * 3) + 'l39 -16', null, '#5d391b', 1.5)
  } else if (id === 'mill') {
    relief('M31 30L40 20L49 30L57 72H23Z')
    relief('M19 72H61V77H19ZM36 70V59Q40 52 44 59V70Z', '#52341d')
    c.translate(40, 33)
    c.rotate(-0.79)
    for (let i = 0; i < 4; i++) {
      c.rotate(Math.PI / 2)
      relief('M-3 0V-39H7V-12H2V0Z', bright)
      for (let j = 15; j < 39; j += 5) paint(c, 'M-1 -' + j + 'h8', null, '#815327', 2)
    }
    disc(c, 0, 0, 6, '#bf8a49', dark, 2)
  } else if (id === 'industrial_methods') {
    c.save()
    c.translate(49, 31)
    for (let i = 0; i < 10; i++) {
      c.rotate(Math.PI / 5)
      relief('M-5 -19L-4 -28H4L5 -19Z')
    }
    disc(c, 0, 0, 21, m, dark, 1.5)
    disc(c, 0, 0, 11, '#1a2126', bright, 2)
    c.restore()
    relief('M5 74L8 18H19L21 46L37 35V46L54 35V46L71 35V74Z')
    for (let i = 0; i < 5; i++) relief('M' + (11 + 12 * i) + ' 55h6v11h-6Z', '#1e2122')
  } else {
    for (const d of ['M40 18V40H12V61', 'M40 40H68V61', 'M40 40V61']) {
      paint(c, d, null, dark, 9)
      paint(c, d, null, m, 5)
    }
    relief('M40 2L58 19L40 36L22 19Z')
    disc(c, 40, 19, 6, '#17202b', bright, 2)
    for (const x of [12, 40, 68]) disc(c, x, 64, 10, m, dark, 2)
  }
  return c.canvas
}
export function bust() {
  const c = surface(240, 300, 2),
    bronze = gold(c, 298)
  paint(
    c,
    'M10 290L18 241Q21 224 46 215L89 195L92 165Q80 155 75 130Q59 127 63 100L69 97Q54 18 114 14Q178 7 171 97Q185 92 177 119L166 133Q160 154 148 165L150 194L202 218Q221 225 223 244L230 290Z',
    grad(c, 214, 120, ['#efdbac', '#aa8c62', '#756042', '#383331', '#141a1e']),
    bronze,
    4,
  )
  paint(
    c,
    'M86 189L120 220L151 189L181 215L161 229L173 240L130 290H110L66 240L79 229L60 215Z',
    '#25292c',
    bronze,
    3,
  )
  paint(c, 'M86 189L120 220L151 189L120 286Z', bronze, dark, 2)
  paint(c, 'M111 220H129L123 235L130 264L120 286L110 264L117 235Z', '#202328')
  grit(c, 18)
  return c.canvas
}
function infantry() {
  const c = surface(160, 80, 2)
  c.drawImage(panel(160, 80, 'blue'), 0, 0, 160, 80)
  paint(c, 'M14 49H146', null, gold(c), 1.8)
  // Crossed rifles, with the right and lower strips reserved for live data.
  for (const side of [-1, 1]) {
    c.save()
    c.translate(61, 28)
    c.scale(side, 1)
    paint(
      c,
      'M-36 12L-20 3L-17 5L10 -8L12 -6L35 -17L36 -14L13 -3L8 1L-14 10L-16 9L-32 18Z',
      gold(c, 38),
      dark,
      1,
    )
    c.restore()
  }
  return c.canvas
}
async function fields() {
  const c = surface(512, 512)
  c.drawImage(await loadImage('art/round27/sources/grass.jpg'), 0, 0, 512, 512)
  const pixels = c.getImageData(0, 0, 512, 512),
    a = pixels.data
  const swatches = [
    [148, 129, 73],
    [95, 103, 59],
    [181, 148, 87],
    [123, 94, 55],
    [157, 136, 70],
    [109, 116, 63],
  ]
  const wave = (n) => Math.sin((n * 2 * Math.PI) / 512)
  const wrap = (n) => (n + 1024) % 512
  // Variable strip widths and staggered headlands on a periodic domain.
  const strips = [0, 91, 227, 296, 421, 512]
  const cuts = [
    [0, 180, 259, 392],
    [0, 89, 302],
    [0, 166, 289, 404],
    [0, 210, 334],
    [0, 117, 260, 437],
  ]
  const hedges = []
  for (let y = 0; y < 512; y++)
    for (let x = 0; x < 512; x++) {
      const u = wrap(x + y + 12 * wave(y) + 4 * wave(3 * x - y))
      const i = strips.findLastIndex((n) => n <= u)
      const v = wrap(y - x + 77 * i + 9 * wave(x + 2 * y) + 6 * wave(2 * x))
      const j = cuts[i].findLastIndex((n) => n <= v),
        k = (y * 512 + x) * 4
      const f = (i * 3 + j * 5 + i * j * 2) % 6
      const edge = Math.min(u - strips[i], v - cuts[i][j])
      const rows = Math.sin((f % 2 ? u : v) * 1.6)
      const value =
        (a[k] + a[k + 1] - 225) * 0.34 + rows * 7 + 9 * wave(x + y) + 5 * wave(4 * x - 3 * y)
      const color = edge < 3 ? [65, 67, 36] : swatches[f]
      for (let z = 0; z < 3; z++) a[k + z] = color[z] + value
      if (edge < 1.5 && wave(2 * x + y) + wave(4 * y - x) > 0.38 && (x + y) % 3 === 0)
        hedges.push([x, y])
    }
  c.putImageData(pixels, 0, 0)
  // Wrap the canopy and cast shadow at the tile edges as well.
  for (const [x, y] of hedges)
    for (const dx of [-512, 0, 512])
      for (const dy of [-512, 0, 512]) {
        const px = x + dx,
          py = y + dy,
          r = 1.8 + ((x * 17 + y * 3) % 5) * 0.58
        if (px < -10 || py < -10 || px > 522 || py > 522) continue
        disc(c, px + 2, py + 3, r * 1.2, '#211c13a0')
        disc(c, px, py, r, '#303c22')
        disc(c, px - 1, py - 1, r * 0.72, '#58602b')
        disc(c, px - 1.8, py - 1.8, r * 0.44, '#868044')
      }
  return c.canvas
}
export async function masters() {
  const map = {
    crest: crest(),
    agenda_frame: panel(256, 256, 'frame'),
    flag_frame: panel(144, 96, 'flag'),
    infantry: infantry(),
    person_silhouette: bust(),
    farmland: await fields(),
  }
  for (const mode of styles)
    map[mode === 'normal' ? 'action_button' : 'action_button_' + mode] = panel(224, 88, mode)
  for (const id of ['zoom_in', 'grain_crate', 'mill', 'industrial_methods', 'coordination'])
    map[id] = icon(id)
  for (const id of ['truck', 'grain_depot', 'menu_scene'])
    map[id] = await loadImage('art/round27/masters/' + id + '.png')
  return map
}
