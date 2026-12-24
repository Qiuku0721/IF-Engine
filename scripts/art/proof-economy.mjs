import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { json } from './check.mjs'

const options = {
  'official.channel:dispatch': ['inbound', '调入粮食', 'Bring in grain', 4],
  'official.channel:mill': ['mill', '磨坊夜班', 'Night shift', 8],
  'ember.isles:condense': ['nets', '架设凝露网', 'Fit dew nets', 8],
  'ember.isles:unseal': ['cistern', '开启应急水窖', 'Open cistern', 4],
}
export async function economyProofs({ root, report, begin, save, box, label, rule, nine, context }) {
  const { items, disabledOpacity } = json('art/round32/layout.json')
  const images = {}
  for (const id of Object.keys(items))
    images[id] = await loadImage('art/round32/art.economy/' + id + '.png')
  report.economyChecks = json(root + '/economy.json')
  const gold = '#edc689', ivory = '#f9ebce'
  function icon(id, x, y, disabled = false) {
    const c = context()
    c.save()
    if (disabled) c.globalAlpha = disabledOpacity
    c.drawImage(images[id], x, y, 40, 40)
    c.restore()
  }
  for (const tag of ['zh-CN', 'en-GB']) for (const scale of [1, 1.5, 2]) {
    const zh = tag === 'zh-CN', tr = (a,b) => zh ? a : b
    function page(name, title, height = 720) {
      begin(name + '-' + tag + '-' + 720 * scale, 1280, height, scale)
      box(0,0,1280,height,'#0c141c')
      nine('resource_bar',-4,-4,1288,84)
      label(title,42,10,900,56,26,ivory,'left')
      label('IF ENGINE    /    32',940,10,290,56,18,gold,'right')
    }
    for (const group of ['A05','A06']) {
      const ids = Object.keys(items).filter(id => items[id].batch.startsWith(group))
      assert.equal(ids.length, group === 'A05' ? 64 : 52)
      page(group, group === 'A05' ? tr('资源与经济','Resources and economy') :
        tr('建筑与工业','Buildings and industry'), 104 + 70 * ids.length / 4)
      ids.forEach((id,i) => {
        const x = 24 + i%4 * 309, y = 90 + Math.floor(i/4)*70
        box(x,y,301,62,'#19252e')
        box(x+4,y+5,52,52,'#d2ba91')
        icon(id,x+10,y+11)
        icon(id,x+62,y+11)
        label(items[id][tag],x+105,y+4,134,54,16,ivory,'left',2)
        nine('icon_button_disabled',x+243,y+4,54,54)
        icon(id,x+250,y+11,true)
      })
      save()
    }
    for (const [name,resource] of [['channel','grain_crate'],['isles','water']]) {
      const p = json(root + '/' + name + '/preview/report.json').preview
      const north = name === 'channel'
      const heading = north ? tr('北海   /   粮食调度','North Sea   /   Grain dispatch') :
        tr('余烬群岛   /   淡水供应','Ember Isles   /   Water supply')
      page('economy-' + name, heading)
      const unit = north ? tr('箱','crates') : tr('份','units')
      const initial = p.initial.industry.stock
      icon(resource,52,111)
      label(tr('初始库存','Opening stock')+'    '+initial+' '+unit,110,99,520,64,25,ivory,'left')
      label(tr('议案分支对照    /    48 小时','Decision outcomes    /    48 hours'),640,99,580,64,20,gold,'right')
      rule(46,182,1188)
      const heads = [tr('方案','Option'),tr('即时变化','Change'),tr('即时库存','On hand'),tr('最近产量','Last output'),tr('期末库存','Closing stock')]
      const xs = [50,365,580,795,1010]
      heads.forEach((s,i)=>label(s,xs[i],201,i ? 210 : 300,54,18,gold))
      for (const [i,b] of p.branches.entries()) {
        const [id,cn,en,output] = options[b.option.key]
        const now = b.immediate.industry.stock, end = b.result.industry
        assert.equal(end.last_output,output)
        assert.ok(items[id === 'inbound' ? resource : id].usage.includes(b.option.key))
        const delta = now - initial, y = 270+i*134
        box(46,y,1188,116,i ? '#18232d' : '#202e38')
        icon(id,76,y+38)
        label(tr(cn,en),132,y,212,116,22,ivory,'left')
        const values = [(delta>0?'+':'')+delta,now,end.last_output,end.stock]
        for (const [j,key] of [delta < 0 ? 'water' : delta ? 'inbound' : 'stock','stock','supply',resource].entries()) {
          const x = xs[j+1]
          icon(key,x+38,y+38)
          label(String(values[j]),x+88,y,96,116,27,j===3?gold:ivory)
        }
      }
      rule(46,562,1188)
      label(tr('即时变化只计入议案生效时的增减。最近产量为最后一次生产结算值。',
        'Change is measured when the decision takes effect. Last output covers one production cycle.'),
        58,583,1164,72,19,ivory,'left',2)
      save()
    }
  }
}
