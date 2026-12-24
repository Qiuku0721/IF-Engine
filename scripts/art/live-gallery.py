"""Build an offline contact sheet from unmodified screenshots. No room or save files."""
from pathlib import Path
import html, json, re, hashlib, sys
root = Path(sys.argv[1])
groups = {
    '战略地图': [('live-art/'+n,t) for n,t in zip(['map-0','map-1','map-2','map-3','channel','orders'],['余烬群岛 · 归属','实际控制','物资库存','运输服务','北海 · 战略地图','北海 · 军令栏'])],
    '内政厅': [('office/isles-0','政治与议案'),('office/channel-1','财政预算'),('live-art/people','人口就业'),('office/isles-3','工业生产'),('live-art/works','建筑工程'),('office/channel-5','科技研究'),('office/isles-6','修正来源'),('live-art/technology-detail','科研明细')],
    '指挥部': [('command/'+n,t) for n,t in zip(['channel-0','joint-1','joint-2','joint-3','joint-4','joint-5','joint-6'],['陆军调度','海军行动','空军行动','联合指挥','战况战果','后勤运输','编制装备'])],
    '政务院': [('council/minister-0','内阁职务'),('council/talk-1','外交关系'),('council/talk-2','条约谈判'),('council/isles-3','雾港供水'),('live-art/event-detail','供水议案明细'),('council/isles-4','事件记录'),('council/isles-5','AI 委托'),('council/talk-6','决策回执')],
    '主菜单': [('menu/'+n,t) for n,t in zip(['home','scenarios','country-ember.isles','saves','version','damaged'],['主菜单','剧本','选国','存档','版本提示','损坏存档'])],
    '多人大厅': [('lobby/'+n,t) for n,t in zip(['ember.isles-room','ember.isles-ready','event','ember.isles-offline','ember.isles-restored','mismatch'],['房间','准备','供水选择','掉线','主机恢复','配置冲突'])],
}
out=['''<!doctype html><html lang="zh"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>IF Engine · 实机验收</title>
<style>body{margin:3% auto;padding:0 4%;max-width:1536px;background:#0c141d;color:#f2e6cc;font:16px/1.6 "Microsoft YaHei",sans-serif}h1{font:36px Georgia,serif;color:#edc78d}h2{border-bottom:1px solid #946e3f;padding:16px 0;font-weight:500}nav{display:flex;gap:24px;flex-wrap:wrap}a{color:#efc688;text-decoration:none}section{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(480px,100%),1fr));gap:22px}img{width:100%;display:block;border:1px solid #66563c;margin-bottom:6px}img:hover{border-color:#ffe098}small{float:right;color:#9ab4bb}p{color:#b9cbd1}</style><h1>IF Engine　·　43.1 – 43.6</h1><p>实机验收　/　Windows　·　点击查看原始截图。战局由 Bevy 渲染，菜单与大厅由 WPF 控件渲染。</p><nav>''']
out.extend(f'<a href="#s{i}">{g}</a>' for i,g in enumerate(groups))
out.append('</nav>')
entries=[]
for i,(group,items) in enumerate(groups.items()):
    out.append(f'<h2 id="s{i}">{group}</h2><section>')
    for name,title in items:
        path=name+'.png'
        data=(root/path).read_bytes()
        w,h=[int.from_bytes(data[j:j+4],'big') for j in [16,20]]
        assert (w,h) in [(1280,720),(1920,1080)] and data[:4]==b'\x89PNG'
        entries.append(dict(path=path,title=title,sha256=hashlib.sha256(data).hexdigest()))
        out.append(f'<a href="{path}"><img loading="lazy" src="{path}" alt="{html.escape(title)}"><small>{w} × {h}</small>{title}</a>')
    out.append('</section>')
out.append('</html>')
(root/'index.html').write_text(''.join(out),encoding='utf8')
(root/'captures.json').write_text(json.dumps(entries,ensure_ascii=False,indent=2),encoding='utf8')
print(len(entries),'captures')
for d in ['live-art','office','command','council']:
    logs=list((root/d).glob('*.log'))
    sizes=[int(n) for log in logs for n in re.findall('screen texture cache rgba=(\\d+)',log.read_text('utf8'))]
    if sizes: print(d,len(logs),max(sizes))
