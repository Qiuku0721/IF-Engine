import assert from 'node:assert/strict'
import { loadImage } from '@napi-rs/canvas'
import { json } from './check.mjs'

export async function developmentProofs({ root, report, begin, save, box, label, rule, nine, context }) {
  const { items, disabledOpacity } = json('art/round33/layout.json')
  const images = {}
  for (const id of Object.keys(items))
    images[id] = await loadImage('art/round33/art.development/' + id + '.png')
  report.developmentChecks = json(root + '/development.json')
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
      label('IF ENGINE    /    33',940,10,290,56,18,gold,'right')
    }
    for (const group of ['A07','A14']) {
      const ids = Object.keys(items).filter(id => items[id].batch.startsWith(group))
      assert.equal(ids.length, group === 'A07' ? 40 : 24)
      page(group, group === 'A07' ? tr('科技','Technology') :
        tr('国家目标','National objectives'), 104 + 70 * ids.length / 4)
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

    for (const name of ['channel','isles']) {
      const north = name === 'channel'
      const preview = json(root + '/' + name + '/preview/report.json').preview
      const title = north ? tr('北海','North Sea') : tr('余烬群岛','Ember Isles')
      page('development-' + name, title + tr('    /    发展路线试排','    /    Development studies'))
      const tracks = north ? [
        ['industrial_methods','assembly','tooling'],
        ['switching','trucking','planning'],
        ['coordination','expand_industry','secure'],
      ] : [
        ['sanitation','preservation','filtration'],
        ['hull','sonar','convoy'],
        ['reserve_goal','connect','secure'],
      ]
      label(tr('初始库存','Opening stock') + '    ' + preview.initial.industry.stock +
        (north ? tr(' 箱粮食',' grain crates') : tr(' 份淡水',' water units')),52,88,560,44,21,gold,'left')
      label(tr('图标分级示例，不代表剧本解锁条件','Illustrative tiers, independent of scenario rules'),600,88,625,44,18,ivory,'right')
      for (const [i,track] of tracks.entries()) {
        const y = 160 + i*164
        nine('agenda_frame',42,y,1196,144)
        label(i===2 ? tr('国家目标','Objectives') : tr('科技','Technology'),60,y+34,180,76,21,gold)
        rule(244,y+72,932)
        track.forEach((id,j)=>{
          const x=256+j*317
          const {tier}=items[id]
          box(x,y+23,290,98,'#192733')
          nine(['icon_button_selected','icon_button','icon_button_disabled'][j],x+12,y+45,54,54)
          icon(id,x+19,y+52,j===2)
          label('0'+tier,x+80,y+29,190,26,16,gold,'left')
          label(items[id][tag],x+80,y+55,200,56,19,ivory,'left',2)
        })
      }
      save()
    }
  }
}

