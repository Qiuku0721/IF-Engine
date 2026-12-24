import { loadImage } from '@napi-rs/canvas'
import { panel } from './metal.mjs'
import { json } from './check.mjs'

export async function militaryProofs({ root, report, begin, save, box, label, nine, flag, context }) {
  const {items,slots,disabledOpacity} = json('art/round34/layout.json')
  const plate = panel(160,80,'blue')
  const images = {}
  for (const [id,item] of Object.entries(items))
    images[id] = await loadImage('art/round34/'+item.pack+'/'+id+'.png')
  report.militaryChecks = json(root+'/military.json')
  function draw(id,x,y,scale=1,opacity=1) {
    const c=context(), [w,h]=items[id].size
    c.save()
    c.globalAlpha=opacity
    c.drawImage(images[id],x,y,w*scale,h*scale)
    c.restore()
  }
  const gold='#edc689', ivory='#f9ebce'
  for(const tag of ['zh-CN','en-GB']) for(const scale of [1,1.5,2]) {
    const tr=(a,b)=>tag==='zh-CN'?a:b
    function page(id,title,height=720) {
      begin(id+'-'+tag+'-'+720*scale,1280,height,scale)
      box(0,0,1280,height,'#0c141c')
      nine('resource_bar',-4,-4,1288,84)
      label(title,42,10,900,56,26,ivory,'left')
      label('IF ENGINE    /    34',940,10,290,56,18,gold,'right')
    }
    page('A08',tr('军事单位与命令状态','Unit and order symbols'),1230)
    Object.keys(items).slice(0,64).forEach((id,i)=>{
      const x=24+i%4*309,y=90+Math.floor(i/4)*70
      box(x,y,301,62,'#19252e')
      if(id==='infantry') {
        draw(id,x+6,y+5,.65)
        label(items[id][tag],x+118,y+4,172,54,16,ivory,'left')
        return
      }
      box(x+4,y+5,52,52,'#d2ba91')
      draw(id,x+10,y+11)
      draw(id,x+62,y+11)
      label(items[id][tag],x+105,y+4,134,54,16,ivory,'left',2)
      nine('icon_button_disabled',x+243,y+4,54,54)
      draw(id,x+250,y+11,1,disabledOpacity)
    })
    save()
    const titles=[tr('步兵武器与火炮','Small arms and artillery'),tr('装甲与运输车辆','Armour and transport'),
      tr('水面舰艇与潜艇','Surface ships and submarines'),tr('飞机','Aircraft')]
    titles.forEach((title,i)=>{
      const batch='A09-'+(i+1)
      page(batch,tr('装备图鉴','Equipment register')+'    /    '+title)
      Object.keys(items).filter(id=>items[id].batch===batch).forEach((id,j)=>{
        const x=34+j%3*408,y=108+Math.floor(j/3)*298
        nine('agenda_frame',x,y,396,282)
        box(x+18,y+18,360,171,j<3?'#162637':'#c7b995')
        draw(id,x+54,y+43)
        label('0'+(j+1),x+24,y+201,52,48,18,gold)
        label(items[id][tag],x+78,y+201,290,48,22,ivory,'left')
      })
      save()
    })
    for(const name of ['channel','isles']) {
      const north=name==='channel'
      const preview=json(root+'/'+name+'/preview/report.json').preview
      page('military-'+name,(north?tr('北海','North Sea'):tr('余烬群岛','Ember Isles'))+
        tr('    /    陆海空编制试排','    /    Formation studies'))
      label(tr('编制与数量为示例','Illustrative formations and counts'),52,83,560,48,19,gold,'left')
      label(tr('初始库存','Opening stock')+'    '+preview.initial.industry.stock+
        (north?tr(' 箱粮食',' grain crates'):tr(' 份淡水',' water units')),654,83,570,48,19,ivory,'right')
      const rows=north ? [['division','infantry','supplied'],['fleet','cruiser','moving'],['wing','intercept','waiting']]
        : [['battalion','infantry','entrenched'],['fleet','frigate','engaging'],['wing','patrol','low_supply']]
      rows.forEach(([rank,unit,status],i)=>{
        const y=145+i*181
        nine('agenda_frame',40,y,1200,161)
        const count=String([999,1,24][i])
        const x=330
        box(x,y+25,510,111,'#122337')
        draw(rank,78,y+60)
        label(items[rank][tag],137,y+32,170,97,21,gold,'left')
        const c=context()
        c.save()
        c.translate(x+20,y+40)
        if(!i) draw(unit,0,0)
        else {
          c.drawImage(plate,0,0,160,80)
          draw(unit,39,6)
        }
        flag(preview.country,...slots.flag)
        label('★'.repeat(3-i),...slots.rank,16,gold)
        label(count,...slots.count,24,ivory)
        c.restore()
        label(items[unit][tag],x+207,y+30,284,100,22,ivory,'left')
        nine('icon_button_selected',888,y+53,54,54)
        draw(status,895,y+60)
        label(items[status][tag],965,y+35,235,90,21,gold,'left',2)
      })
      save()
    }
  }
}
