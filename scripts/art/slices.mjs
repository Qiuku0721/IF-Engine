// Draw the runtime 2x bitmap. All destination coordinates are logical pixels.
import assert from 'node:assert/strict'

export function drawComponent(c, src, spec, x, y, w, h) {
  const [width, height] = spec.size
  if (!spec.slice) {
    assert.ok(Math.abs(w * height - h * width) < 0.01, 'fixed asset aspect ratio changed')
    c.drawImage(src, x, y, w, h)
    return
  }
  const [l, t, r, b] = spec.slice
  function spans(before, after, source, target) {
    assert.ok(source > before + after && target > before + after, 'empty stretch area')
    return [
      [0, before, 0, before],
      [before, source - before - after, before, target - before - after],
      [source - after, after, target - after, after],
    ]
  }
  const density = src.width / width
  assert.equal(src.height / height, density)
  for (const [sx, sw, dx, dw] of spans(l, r, width, w))
    for (const [sy, sh, dy, dh] of spans(t, b, height, h))
      c.drawImage(
        src,
        sx * density,
        sy * density,
        sw * density,
        sh * density,
        x + dx,
        y + dy,
        dw,
        dh,
      )
}
