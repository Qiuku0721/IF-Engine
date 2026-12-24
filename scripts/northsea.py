"""Rebuild the editable North Sea vector sample from two Natural Earth v5.1.2 GeoJSON files."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def load(name):
    return json.loads((ROOT / 'output' / name).read_text(encoding='utf8'))['features']

def point(lon, lat):
    return [round((lon + .8)*160000), round((52.47-lat)*256000)]

def visible(p):
    return -.8 < p[0] < 5.18 and 49.98 < p[1] < 52.47

cities = {
    'London':('london','伦敦'), 'Middelburg':('middelburg','米德尔堡'),
    'Mons':('mons','蒙斯'), 'Southend-on-Sea':('southend','绍森德'),
    'Arras':('arras','阿拉斯'), 'Gent':('gent','根特'),
    'Cambridge':('cambridge','剑桥'), 'Ipswich':('ipswich','伊普斯威奇'),
    'Brighton':('brighton','布赖顿'), 'Luton':('luton','卢顿'),
    'Dover':('dover','多佛'), 'Utrecht':('utrecht','乌得勒支'),
    'Haarlem':('haarlem','哈勒姆'), 'Calais':('calais','加来'),
    'Brugge':('brugge','布鲁日'), 'Namur':('namur','那慕尔'),
    'Charleroi':('charleroi','沙勒罗瓦'), 'Rotterdam':('rotterdam','鹿特丹'),
    'Lille':('lille','里尔'), 'Antwerpen':('antwerpen','安特卫普'),
    'The Hague':('hague','海牙'), 'Brussels':('brussels','布鲁塞尔'),
    'Amsterdam':('amsterdam','阿姆斯特丹')
}
aliases={'gent':['Gand','Ghent'],'brugge':['Bruges'],'brussels':['Bruxelles','Brussel'],
         'antwerpen':['Antwerp','Anvers'],'hague':['Den Haag',"'s-Gravenhage"],'lille':['Rijsel']}
extra = {
    'GBR':[(-.65,52.2),(-.63,51.45),(-.62,50.99),(.32,50.94),(.58,51.27),(.25,51.8),
           (.95,51.88),(1.36,52.38),(.74,52.32),(1.24,51.32),(.78,51.01)],
    'FRA':[(1.76,50.71),(1.83,50.28),(2.29,50.12),(2.41,50.66),(2.4,51.02),
           (3.27,50.17),(3.58,50.35),(4.06,50.08)],
    'BEL':[(2.9,51.1),(3.25,50.83),(4.93,51.17),(4.86,50.9)],
    'NLD':[(4.78,51.59),(4.74,52.08),(4.14,51.65),(5.01,51.81)]
}
dates=['1939-09-01','1940-07-01']
countries={'GBR':'英国','FRA':'法国','BEL':'比利时','NLD':'荷兰','DEU':'德国'}
def country(k):
    return 'ns:'+k.lower()
labels={country(k):v for k,v in countries.items()}
colors=dict(zip(labels,[0xe0b090,0x98bbd1,0xe4ca7d,0x9fc8aa,0xb0a6bd]))
features=[]; history={}; places=[]; cells=[]; admins=[]
sea='ns:sea'
labels[sea]='北海与英吉利海峡'
features.append(dict(id=sea,kind='sea',terrain='water',rgb=255,multipart=True))
seeds={k:{} for k in extra}
for k in extra:
    for suffix,title in [('n','北部'),('s','南部')]:
        admin=country(k)+'_'+suffix
        admins.append(admin)
        labels[admin]=countries[k]+title+'调度区'

def add(k,slug,zh,coord):
    region='ns:r_'+slug
    p=point(*coord)
    seeds[k][region]=p
    labels[region]=zh
    n=len(features)
    features.append(dict(id=region,kind='land',terrain='generic',rgb=0x210000+n,multipart=True))
    cells.append(dict(region=region,resource='ns:grain',opening=12+n*19%90,base_output=4+n%9,daily_need=6))
    admin=country(k)+('_n' if coord[1]>{'FRA':50.5,'BEL':50.9,'GBR':51.6,'NLD':51.95}[k] else '_s')
    history[region]=[dict(owner=country(k),controller=country(k if i==0 or k=='GBR' else 'DEU'),
                          administration=admin,claims=[],source='west',until=end,**{'from':d})
                     for i,(d,end) in enumerate(zip(dates,['1939-09-02','1940-07-02']))]
    return region,[a//1000 for a in p]

for f in load('neplaces.json'):
    coord=f['geometry']['coordinates']
    if not visible(coord):
        continue
    name=f['properties']['name']
    slug,zh=cities[name]
    r,p=add(f['properties']['adm0_a3'],slug,zh,coord)
    if slug=='dover':
        p[1]-=1
    major=slug in ['london','calais','dover','rotterdam','brussels','lille','antwerpen','amsterdam','gent']
    local={'Brussels':'Bruxelles','The Hague':'Den Haag'}.get(name,name)
    places.append(dict(id='ns:city_'+slug,region=r,anchor=p,priority=2 if major else 1,
        base=name,source='places',aliases=aliases.get(slug,[]),port=sea if slug in ['dover','calais'] else None,
        names=[dict(language=lang,text=text,source=src,until='1940-07-02',**{'from':dates[0]})
               for lang,text,src in [('zh',zh,'names'),('local',local,'places' if name==local else 'names')]]))

for k,points in extra.items():
    for i,p in enumerate(points):
        add(k,k.lower()+str(i),countries[k]+f'分区 {i+1:02}',p)
polygons=[]
for f in load('ne50.json'):
    k=f['properties']['ADM0_A3']
    if k not in seeds:
        continue
    g=f['geometry']
    for poly in ([g['coordinates']] if g['type']=='Polygon' else g['coordinates']):
        if any(map(visible,poly[0])):
            rings=[[point(*p) for p in ring] for ring in poly]
            polygons.append(dict(regions=seeds[k],rings=rings,source='coast'))

def ref(url,loc,lic,precision,confidence,review):
    return dict(reference=url,locator=loc,license=lic,precision=precision,confidence=confidence,review=review)
ne='https://github.com/nvkelso/natural-earth-vector/blob/v5.1.2/geojson/'
pd='Public domain https://www.naturalearthdata.com/about/terms-of-use/'
sources=dict(
    coast=ref(ne+'ne_50m_admin_0_countries.geojson','ADM0_A3 GBR/FRA/BEL/NLD',pd,'1:50m','现代简化轮廓，历史岸线和边界待复核','draft'),
    places=ref(ne+'ne_10m_populated_places_simple.geojson','NAME, coordinates',pd,'1:10m','现代城市中心，按拾取像素核对','checked'),
    west=ref('https://encyclopedia.ushmm.org/content/en/article/german-invasion-of-western-europe-may-1940',
      'The German Invasion of Western Europe / May 1940, France armistice, defeat of Belgium, Rotterdam',
      '仅据史实编写，未复制图文','day','两开局国家级控制关系，未考证逐街边线或民政组织','checked'),
    names=ref('sample.northsea','cities / aliases','项目自编','editorial','现代中文译名、别名与本地名待独立时期审校','draft'),
    sample=ref('sample.northsea','scripts/northsea.py','项目自编','synthetic','调度区、通道、经济数据均为合成','checked'))
src=dict(format=1,version='northsea-1',projection='local cylindrical lon=-0.8+X/160 lat=52.47-Y/256',
    size=[957,637],wrap_x=False,timezone='UTC',dates=dates,features=features,
    geometry=dict(type='vector',fill=sea,polygons=polygons),exclude=[],
    crossings=[dict(id='ns:strait',source='sample',condition='scenario',bidirectional=True,
                    **{'from':'ns:r_dover','to':'ns:r_calais'})],
    countries=list(map(country,countries)),admins=admins,history=history,places=places,sources=sources,
    cartographic_notes=['多佛点北移一像素贴合简化海岸。现代简化轮廓。围垦、岛屿和飞地未复原。按最近锚点划分调度区，允许同区含多个陆块。',
                        '两个单日开局，UTC 零时为编辑约定。归属按战前国家，控制按占领，行政分组为游戏调度用。',
                        '粮食、产能、运输和地形均为演示数值。'],
    style=dict(labels=labels,colors=colors),days=90,resources=['ns:grain'],cells=cells,
    lanes=[dict(to='ns:r_calais',resource='ns:grain',capacity=24,max_capacity=40,travel_days=1,**{'from':'ns:r_dover'})])
assert len(features)==51
src['units']=[dict(id=f'ns:unit_{i}',region=f['id'],personnel=100,equipment=10) for i,f in enumerate(features[1:31])]
src['cartographic_notes'].append('30 个静态单位为合成测试编制。')
(ROOT/'packs/sample.northsea/map.json').write_text(json.dumps(src,ensure_ascii=False,indent=1)+'\n',encoding='utf8')

