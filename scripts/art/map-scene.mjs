export function drawMap(c, a, stamp, sea, z) {
  c.save()
  c.translate(835, 362)
  c.scale(z, z)
  c.translate(-835, -362)
  const tile = (key, size) => {
    c.save()
    c.scale(size / 256, size / 256)
    c.fillStyle = c.createPattern(a[key], 'repeat')
    c.fillRect(-3000, -2000, 7000, 5000)
    c.restore()
  }
  tile('deep_sea', 310)
  function island(x, y, rx, ry, phase) {
    c.save()
    c.beginPath()
    for (let i = 0; i <= 600; i++) {
      const t = (i * Math.PI) / 300,
        r =
          1 +
          0.11 * Math.sin(5 * t + phase) +
          0.05 * Math.cos(13 * t) +
          0.026 * Math.cos(29 * t) +
          0.013 * Math.sin(83 * t)
      c.lineTo(x + rx * r * Math.cos(t), y + ry * r * Math.sin(t))
    }
    c.closePath()
    for (const [width, color] of [
      [58, '#32baa616'],
      [44, '#50c2b620'],
      [32, '#8ad7bb24'],
      [22, '#8ad7bb36'],
      [14, '#afdbcf44'],
      [7, '#eee9ca66'],
      [3, '#ffffdfaa'],
    ]) {
      c.strokeStyle = color
      c.lineWidth = width
      c.stroke()
    }
    c.clip()
    tile('farmland', 284)
    for (let i = 0; i < 90; i++) {
      const u = Math.sin(i * 67) * rx,
        v = Math.cos(i * 17) * ry
      stamp(sea ? 'palm' : i % 2 ? 'woodland' : 'pine', x + u, y + v, 120 + (i % 5) * 32)
    }
    stamp('town', x, y, 216)
    c.restore()
  }
  if (sea) {
    island(515, 50, 210, 178, 1)
    island(1210, 650, 164, 124, 3)
    island(1240, 64, 121, 74, 5)
    island(714, 420, 222, 166, 2)
  } else {
    island(570, 862, 930, 628, 3)
    island(700, -300, 890, 415, 2)
    stamp('white_cliff', 623, 130, 177)
    stamp('city', 1120, 536, 232)
    stamp('village', 619, 489, 132)
  }
  function line(id, x, y, u, v, h) {
    c.save()
    c.translate(x, y)
    c.rotate(Math.atan2(v - y, u - x))
    c.drawImage(a[id], 0, -h / 2, Math.hypot(v - y, u - x), h)
    c.restore()
  }
  if (!sea) {
    line('frontier', 940, 272, 1040, 494, 42)
    line('frontier', 1040, 494, 930, 814, 42)
    line('rails', 445, 730, 830, 371, 31)
    line('supply_line', 835, 366, 1120, 536, 35)
  } else line('wake', 936, 345, 1260, 201, 34)
  stamp(sea ? 'harbor' : 'town', 835, 362, 204)
  stamp('selection', 835, 362, 119)
  stamp('shadow', 1135, 90, 435)
  stamp('cloud', 1200, 70, 412)
  stamp('mist', 512, 675, 542)
  c.restore()
}
