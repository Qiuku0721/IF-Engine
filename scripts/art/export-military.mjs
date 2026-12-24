import { ordnance } from './military-ordnance.mjs'
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { rows, layout } from './check.mjs'
import { surface, masters } from './metal.mjs'
import { badge } from './military-layers.mjs'

const [, , root, scales] = process.argv
mkdirSync(root)
if (scales) for (const n of [1,1.5]) mkdirSync(scales+'/'+n,{recursive:true})
const items = {}, version = '0.34.0'
const packs = ['military','arms','vehicles','ships','aircraft']
const names = [
  'Infantry|Motor infantry|Mech infantry|Mountain infantry|Marines|Paratroops|Cavalry|Light armour|Heavy armour|Artillery|Anti-tank|Air defence|Engineers|Scouts|Signals|Medical|Transport corps|Garrison',
  'Battleship|Battlecruiser|Aircraft carrier|Heavy cruiser|Light cruiser|Destroyer|Frigate|Submarine|Torpedo boat|Minesweeper|Freighter|Supply ship',
  'Air superiority|Air patrol|Interception|Fighter escort|Ground support|Naval strike|Interdiction|Air recon|Airlift|Airdrop',
  'Rank|Battalion|Regiment|Brigade|Division|Corps|Army|Fleet|Air wing|Headquarters',
  'Supplied|Low supply|Encircled|Short of kit|Casualties|Fatigue|Low morale|Entrenched|Moving|Engaged|Retreating|Refitting|Waiting|Disorganised',
  'Rifle|Machine gun|Mortar|Howitzer|Anti-tank gun|Anti-aircraft gun',
  'Cargo truck|Armoured car|Half-track|Light tank|Medium tank|Artillery tractor',
  'Escort ship|Cruiser|Capital ship|Submarine profile|Cargo ship|Landing craft',
  'Fighter|Attack aircraft|Bomber|Scout plane|Transport plane|Flying boat',
].flatMap(line=>line.split('|'))
const inventory = rows('core').filter(r=>r.交付轮次==='34')
assert.equal(names.length,inventory.length)
function profile(sheet,i) {
  const x = i%2*768, y = Math.round(Math.floor(i/2)*1024/3)
  const h = Math.round((Math.floor(i/2)+1)*1024/3)-y
  const c = surface(576,240)
  const ratio = Math.min(552/768,224/h)
  c.drawImage(sheet,x,y,768,h,(576-768*ratio)/2,8,768*ratio,224)
  return c.canvas
}
for (const [index,name] of packs.entries()) {
  const pack = 'art.'+name, dir = root+'/'+pack
  mkdirSync(dir)
  const images = {}, icons = {}
  const sheet = index > 1 && await loadImage('art/round34/masters/'+name+'.png')
  if (sheet) assert.deepEqual([sheet.width,sheet.height],[1536,1024])
  let cell = 0
  for (const [i,r] of inventory.entries()) {
    if (index ? r.批次 !== 'A09-'+index : !r.批次.startsWith('A08')) continue
    const id = r.资源键.split(':')[1], file = id+'.png'
    const bitmap = index === 1 ? ordnance(id) : sheet ? profile(sheet,cell++) : id==='infantry' ? (await masters()).infantry : badge(id)
    const w = bitmap.width/2, h = bitmap.height/2
    const table = w===40 ? icons : images
    table[r.资源键] = file
    items[id] = { pack, size:[w,h], batch:r.批次, usage:r.用途, design:r.设计条目,
      'zh-CN':r.名称,'en-GB':names[i] }
    writeFileSync(dir+'/'+file,bitmap.toBuffer('image/png'))
    if (scales) for (const n of [1,1.5]) {
      const c = surface(w,h,n)
      c.drawImage(bitmap,0,0,w,h)
      writeFileSync(scales+'/'+n+'/'+file,c.canvas.toBuffer('image/png'))
    }
  }
  writeFileSync(dir+'/manifest.toml',`format = 3
id = "${pack}"
version = "${version}"
api_version = 1
depends = ["art.core@=0.28.0"]
resources = "resources.json"
`)
  writeFileSync(dir+'/resources.json',JSON.stringify({icons,images},null,2)+'\n')
}
writeFileSync(root+'/layout.json',JSON.stringify({version,density:2,disabledOpacity:0.46,
  slots:layout.infantry,bindings:{'ember.isles:watch':'art.core:infantry'},items},null,2)+'\n')

