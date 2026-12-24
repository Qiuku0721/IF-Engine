import assert from 'node:assert/strict'
import { readdirSync, readFileSync, writeFileSync, statSync } from 'node:fs'
import { loadImage } from '@napi-rs/canvas'
import { json, rows, sha } from './check.mjs'
import { surface } from './metal.mjs'

const root = process.argv[2], dir = 'art/round34'
const layout = json(dir+'/layout.json'), items = layout.items
const inventory = rows('core').filter(r=>r.交付轮次==='34')
const accepted = rows('register').filter(r=>r.交付轮次==='34' && r.状态==='已验收')
assert.equal(accepted.length,88)
assert.equal(new Set(Object.values(items).map(v=>v['en-GB'])).size,88)
assert.deepEqual(Object.keys(items),inventory.map(r=>r.资源键.split(':')[1]))
const files = path => readdirSync(path,{recursive:true}).map(f=>f.replaceAll('\\','/')).sort()
const tracked = new Set()
for (const line of readFileSync(dir+'/files.sha256','utf8').trim().split(/\r?\n/)) {
  const [digest,path] = line.split('  ')
  assert.equal(sha(path),digest,path)
  tracked.add(path)
}
const runtime = files(dir).filter(f=>f.startsWith('art.') || f==='layout.json')
assert.deepEqual(files(root+'/military'),runtime)
for (const f of runtime) {
  const path = dir+'/'+f
  if (!statSync(path).isFile()) continue
  assert.ok(tracked.has(path))
  assert.equal(sha(path),sha(root+'/military/'+f),f)
}
const masks = new Map(), disabled = new Map(), hashes = {}
function measure(id,img,alpha,map) {
  const c = surface(40,40)
  c.fillStyle='#18222a'
  c.fillRect(0,0,40,40)
  c.globalAlpha=alpha
  c.drawImage(img,0,0,40,40)
  const data=c.getImageData(0,0,40,40).data, mask=new Set()
  for(let i=0;i<data.length;i+=4)
    if(3*data[i]+6*data[i+1]+data[i+2]>330+800*alpha) mask.add(i)
  assert.ok(mask.size>=30,id)
  map.set(id,mask)
}
for(const row of inventory) {
  const id=row.资源键.split(':')[1], item=items[id], record=accepted.find(r=>r.资源键===row.资源键)
  const pack=dir+'/'+item.pack, file=id+'.png'
  const catalog=json(pack+'/resources.json')
  const icon=item.size[0]===40
  assert.equal((icon?catalog.icons:catalog.images)[row.资源键],file)
  assert.deepEqual(item.size, row.批次.startsWith('A09') ? [288,120] : id==='infantry' ? [160,80] : [40,40])
  for(const k of ['批次','名称','来源方式','交付轮次']) assert.equal(record[k],row[k])
  assert.equal(record.归属包,item.pack)
  assert.equal(record.使用页面或对象键,row.用途)
  assert.equal(record.成品路径,pack+'/'+file)
  assert.equal(record.SHA256,sha(record.成品路径))
  for(const k of ['母版路径','来源网址或记录','许可及证据','验收证据']) assert.ok(statSync(record[k]).size)
  assert.deepEqual([item.batch,item.design,item.usage,item['zh-CN']],[row.批次,row.设计条目,row.用途,row.名称])
  hashes[id]=[]
  for(const scale of [1,1.5,2]) {
    const path=(scale===2?pack:root+'/military-scales/'+scale)+'/'+file
    const img=await loadImage(path), {width:w,height:h}=img
    assert.deepEqual([w,h],item.size.map(n=>n*scale))
    hashes[id].push(sha(path))
    const c=surface(w,h)
    c.drawImage(img,0,0)
    const data=c.getImageData(0,0,w,h).data
    let solid=0
    for(let i=0;i<w*h;i++) {
      const a=data[4*i+3]
      if(a>=128) solid++
      if(id!=='infantry' && (i<w || i>=w*(h-1) || i%w===0 || i%w===w-1))
        assert.ok(a<48,id+' edge '+scale)
    }
    assert.ok(solid>w*h*.018,id)
    if(icon && scale===1) {
      measure(id,img,1,masks)
      measure(id,img,layout.disabledOpacity,disabled)
    }
  }
}
for(const i of [0,1,2]) assert.equal(new Set(Object.values(hashes).map(v=>v[i])).size,88)
const ids=[...masks.keys()]
assert.equal(ids.length,63)
for(const [round,name] of [[30,'actions'],[31,'systems'],[32,'economy'],[33,'development']]) {
  for(const id of Object.keys(json('art/round'+round+'/layout.json').items)) {
    const img=await loadImage('art/round'+round+'/art.'+name+'/'+id+'.png')
    measure(id,img,1,masks)
    measure(id,img,layout.disabledOpacity,disabled)
  }
}
function compare(map) {
  let pairs=0, nearest={difference:Infinity}
  for(const id of ids) for(const [other,b] of map) {
    if(ids.includes(other) && other<=id) continue
    const difference=map.get(id).symmetricDifference(b).size
    if(difference<nearest.difference) nearest={id,other,difference}
    pairs++
  }
  assert.equal(pairs,63*364+63*31)
  assert.ok(nearest.difference>=16,JSON.stringify(nearest))
  return {pairs,nearest}
}
const checks={normal:compare(masks),disabled:compare(disabled)}
console.log(checks)
writeFileSync(root+'/military.json',JSON.stringify({...checks,hashes},null,2)+'\n')
