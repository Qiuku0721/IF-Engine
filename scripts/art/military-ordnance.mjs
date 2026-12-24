import { surface, paint, disc } from './metal.mjs'

// Display silhouettes only. Dimensions refer to the illustration canvas.
export function ordnance(id) {
  const c = surface(576,240)
  function enamel(top,bottom,wood=false) {
    const g = c.createLinearGradient(0,top,0,bottom)
    const colors = wood ? ['#dfae71','#905832','#573019','#ad7145'] :
      ['#efe2c3','#a7a286','#65654d','#414234','#252724','#786e56']
    colors.forEach((color,i)=>g.addColorStop(i/(colors.length-1),color))
    return g
  }
  const edge='#211f19', glint='#cfbd95'
  const plate = (d,a,b,wood)=>paint(c,d,enamel(a,b,wood),edge,1.6)
  function bar(x,y,w,h,wood=false) {
    plate(`M${x} ${y}h${w}v${h}h-${w}Z`,y,y+h,wood)
  }
  function studs(x,y,n,step=12) {
    for(let i=0;i<n;i++) disc(c,x+i*step,y,1.7,glint,edge,1)
  }
  function wheel(x,y,r) {
    disc(c,x,y,r,'#2b2924','#161714',3)
    for(let i=0;i<56;i++) {
      c.save()
      c.translate(x,y)
      c.rotate(i*Math.PI/28)
      bar(-1,-r,3,6)
      c.restore()
    }
    disc(c,x,y,r*.74,enamel(y-r,y+r),edge,2)
    disc(c,x,y,r*.57,'#4a493b',glint,1)
    for(let i=0;i<10;i++) {
      c.save()
      c.translate(x,y)
      c.rotate(i*Math.PI/5)
      bar(-3,0,6,r*.55)
      disc(c,0,r*.31,2,glint,edge,1)
      c.restore()
    }
    disc(c,x,y,r*.22,enamel(y-r*.22,y+r*.22),edge,2)
  }
  if (id==='rifle' || id==='machine_gun') {
    const light=id==='rifle'
    c.translate(0,light?20:0)
    plate('M28 101L88 97L151 108L198 94V119Q136 118 113 131L30 153Z',97,153,true)
    bar(26,100,6,54)
    bar(144,96,386,10)
    bar(495,86,8,14)
    bar(519,95,22,12)
    paint(c,'M154 114Q150 150 194 132L200 114M172 114L176 126',null,edge,4)
    if (light) {
      plate('M135 112L233 100H453V114L210 119H146Z',100,119,true)
      bar(143,91,92,17)
      bar(218,85,39,8)
      bar(151,98,51,7)
      disc(c,167,110,7,enamel(103,117),edge,1)
      for (const x of [274,380,445]) bar(x,95,8,21)
      studs(205,102,3)
    } else {
      plate('M231 112L286 112L298 157H245Z',112,157)
      bar(158,80,142,43)
      bar(170,72,91,9)
      bar(297,89,164,24)
      for(let x=311;x<456;x+=11) bar(x,91,6,19)
      plate('M416 112H428L472 198H460L422 129L378 198H366Z',110,198)
      bar(356,195,26,6)
      bar(458,195,24,6)
      studs(170,91,10)
      studs(170,113,10)
    }
  } else if(id==='mortar') {
    bar(136,202,156,13)
    plate('M209 199L244 173L278 200Z',173,199)
    c.save()
    c.translate(222,195)
    c.rotate(-.91)
    bar(0,-16,202,32)
    for(const x of [10,88,193]) bar(x,-20,12,40)
    c.restore()
    plate('M285 90L303 80L413 207H398L303 106L333 205H322Z',80,209)
    disc(c,297,94,12,enamel(82,106),edge,2)
    bar(315,203,24,8)
    bar(391,204,29,8)
  } else {
    const aa=id==='aa_gun', low=id==='at_gun'
    plate('M47 193L257 130L350 146L382 195L360 197L299 162L58 208Z',142,206)
    bar(43,200,61,10)
    if(aa) {
      bar(84,172,369,23)
      plate('M208 173L234 106H293L335 173Z',106,173)
      wheel(140,186,33)
      wheel(409,186,33)
    }
    c.save()
    c.translate(aa?264:282,aa?112:low?132:125)
    c.rotate(aa?-.67:low?-.06:-.32)
    const length=aa?138:low?252:193
    bar(-88,-17,134,41)
    bar(0,-13,length,low?17:25)
    bar(0,11,97,14)
    for(const x of [20,45,length-13]) bar(x,-16,14,low?23:31)
    studs(-78,-6,6)
    c.restore()
    if (!aa) {
      plate(low?'M241 159L258 91L294 83L311 168Z':'M223 154L233 63L276 56L296 162Z',60,169)
      studs(245,93,4)
      wheel(268,low?176:165,low?42:55)
    } else disc(c,263,113,21,enamel(92,134),edge,2)
  }
  const pixels=c.getImageData(0,0,576,240)
  let seed=34
  for(let i=0;i<pixels.data.length;i+=4) {
    seed=(Math.imul(seed,1664525)+1013904223)>>>0
    for(let j=0;j<3;j++) pixels.data[i+j]+=(seed/4294967296-.5)*33
  }
  c.putImageData(pixels,0,0)
  return c.canvas
}
