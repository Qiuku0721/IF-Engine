"""Fixed grid inputs for the map-only replay. No external packages or network."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
for tier, nx, ny, n_units, nations in [('S',10,5,30,3),('M',40,25,500,20),('L',125,80,5000,80)]:
    countries=[f'grid:c{i}' for i in range(nations)]
    labels={k:k.split(':')[1] for k in countries}
    colors={k:(0x7099ae+0x6f129*i)%0xffffff for i,k in enumerate(countries)}
    cells=[];history={};features=[];polygons=[];units=[]
    for i in range(nx*ny):
        k=f'grid:r{i}'
        labels[k]=f'R{i}'
        owner=countries[i*nations//(nx*ny)]
        x,y=(i%nx)*12000,(i//nx)*12000
        ring=[[x,y],[x+12000,y],[x+12000,y+12000],[x,y+12000],[x,y]]
        polygons.append(dict(regions={k:[x,y]},rings=[ring],source='grid'))
        features.append(dict(id=k,rgb=i+1,terrain='plain',kind='land',multipart=False))
        cells.append(dict(region=k,resource='grid:grain',opening=i%128,base_output=5,daily_need=1))
        if i<n_units:
            units.append(dict(id=f'grid:u{i}',region=k,personnel=10,equipment=2))
        history[k]=[dict(owner=owner,controller=owner if j==0 or i%3 else countries[-1],
                  administration='grid:admin',claims=[],source='grid',**{'from':d,'until':e})
                  for j,(d,e) in enumerate([('1939-01-01','1940-01-01'),('1940-01-01','1941-01-01')])]
    src=dict(format=1,version='bench-'+tier,projection='pixel',size=[nx*12,ny*12],wrap_x=True,
             timezone='UTC',dates=['1939-01-01','1940-01-01'],features=features,
             geometry=dict(type='vector',fill='',polygons=polygons),exclude=[],crossings=[],
             countries=countries,admins=['grid:admin'],history=history,places=[],units=units,
             sources={'grid':dict(reference='scripts/map-bench.py',locator=tier,license='project',
                         precision='synthetic',confidence='benchmark',review='draft')},
             cartographic_notes=['Synthetic grid'],style=dict(labels=labels,colors=colors),
             days=90,resources=['grid:grain'],cells=cells,lanes=[])
    (root/'output'/f'grid-{tier}.json').write_text(json.dumps(src),encoding='utf8')
