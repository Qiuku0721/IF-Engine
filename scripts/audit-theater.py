"""Read compiled game data and separate research previews. Never edit a map."""
from collections import Counter, deque
from pathlib import Path
import json
import csv

if not __debug__:
    raise RuntimeError("Spatial checks require Python assertions enabled")
ROOT = Path(__file__).resolve().parents[1]


def read(path):
    return json.loads(Path(path).read_text(encoding="utf-8-sig"))


def table(name, headings, rows):
    with Path(name + ".csv").open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(headings.split())
        writer.writerows(rows)


def route(graph, start, goal, blocked=()):
    queue = deque([[start]])
    seen = set(blocked) | {start}
    while queue:
        path = queue.popleft()
        if path[-1] == goal:
            return path
        for node in graph[path[-1]]:
            if node not in seen:
                seen.add(node)
                queue.append(path + [node])
    return []


def pick(atlas, x, y):
    raster = atlas["raster"]
    w, h = raster["size"]
    assert 0 <= x < w and 0 <= y < h
    idx = raster["pixels"][int(y)*w+int(x)]
    assert idx > 0
    return atlas["features"][idx-1]["id"]


def load(name):
    logic = read(name+"/content.json")[0]
    atlas = read(name+"/atlas.json")
    g = logic["geography"]
    land = g["land"]
    regs = logic["scenario"]["regions"]
    assert [r["id"] for r in regs] == land
    graph = {k: [land[j] for j in g["neighbors"][a:b]]
             for k, a, b in zip(land, g["offsets"], g["offsets"][1:])}
    assert all(k != n and k in graph[n] for k in graph for n in graph[k])
    ports = {}
    for place in atlas["places"]:
        k = place["region"]
        assert pick(atlas, *place["anchor"]) == k
        if place["port"]:
            assert [k, place["port"]] in g["coasts"]
            ports[place["id"]] = place["port"]
    print(name, "land",len(land),"water",len(g["water"]),"land edges",sum(map(len,graph.values()))//2,
          "coasts",len(g["coasts"]),"places",len(atlas["places"]),"ports",len(ports),
          "crossings",len(g["crossings"]),"lanes",len(logic["scenario"]["lanes"]))
    return logic, atlas, graph


earth, world, earth_graph = load("earth")
north, atlas, graph = load("north")
late, _, later = load("late")
assert graph == later
assert len(atlas["places"])==23
assert {p["id"]:p["port"] for p in atlas["places"] if p["port"]} == {
    "ns:city_dover":"ns:sea","ns:city_calais":"ns:sea"}
assert (len(north["geography"]["crossings"]),len(north["scenario"]["lanes"]))==(1,1)
assert (read("road.json")["state"]["next_tick"],read("port.json")["state"]["next_tick"])==(12,20)
g = north["geography"]
land = g["land"]
assert world["projection"] == "equirectangular" and world["raster"]["size"] == [2048, 1024]
assert atlas["projection"] == "local cylindrical lon=-0.8+X/160 lat=52.47-Y/256"
assert set(earth["geography"]["administration"].values()) == {"earth:district"}
assert set(earth["geography"]["water"]) == {"earth:ocean"}
assert not any(p["port"] for p in world["places"])
assert not route(graph,"ns:r_calais","ns:r_dover")
assert len(graph) == 50
assert len(earth_graph) == 242
assert g["administration"] == late["geography"]["administration"]
assert g["coasts"] == late["geography"]["coasts"]


def occupation(stage):
    state = read(stage+".json")["state"]
    gov = state["governments"]
    countries = north["scenario"]["countries"]
    return [countries[gov[r["controller"]["slot"]]["country"]] for r in state["regions"]]


road, port = occupation("road"), occupation("port")
early = north["scenario"]["regions"]
end = late["scenario"]["regions"]
assert [k for i,k in enumerate(land) if road[i]!=port[i]] == ["ns:r_calais"]
assert [k for i,k in enumerate(land) if road[i]!=early[i]["controller"]] == ["ns:r_fra3"]
assert all(a["owner"]==b["owner"] for a,b in zip(early,end))
print("date control changes",sum(a["controller"]!=b["controller"] for a,b in zip(early,end)))
rows=[]
for i,k in enumerate(land):
    places=[p for p in atlas["places"] if p["region"]==k]
    p=places[0] if places else None
    zh=next((n["text"] for n in p["names"] if n["language"]=="zh"),p["base"]) if p else ""
    sample=""
    if p:
        x,y=p["anchor"]
        sample=pick(world,(180-.8+x/160)*2048/360,(90-52.47+y/256)*1024/180)
    sea=[water for region,water in g["coasts"] if region==k]
    rows.append([zh,k,g["administration"][k],early[i]["owner"],early[i]["controller"],
                 road[i],port[i],end[i]["controller"]," ".join(graph[k])," ".join(sea),
                 " ".join(t["id"] for t in places if t["port"]),sample,
                 "落海待复核" if sample=="earth:ocean" else "需独立地块" if p else "无独立城点"])
table("north-sea","名称 地块 行政 归属 1939开局控制 演练12时控制 演练20时控制 1940独立开局控制 陆邻 沿海 港口ID 全球底图采样 接入缺口",rows)
table("earth","地块 归属 控制 行政 陆邻 沿海",[
    [r["id"],r["owner"],r["controller"],earth["geography"]["administration"][r["id"]],
     " ".join(earth_graph[r["id"]])," ".join(w for k,w in earth["geography"]["coasts"] if k==r["id"])]
    for r in earth["scenario"]["regions"]])
print("north sea samples",Counter(r[-2] for r in rows if r[-2]))
for stage,controls in [("start",[r["controller"] for r in early]),("road",road),("port",port)]:
    blocked={k for k,c in zip(land,controls) if c!="ns:fra"}
    path=[] if "ns:r_calais" in blocked else route(graph,"ns:r_calais","ns:r_lille",blocked)
    assert len(path)=={"start":3,"road":6,"port":0}[stage]
    print(stage," -> ".join(path) or "no controlled path")

html=(ROOT/"docs/province-preview.html").read_text(encoding="utf8")
draft=json.JSONDecoder().raw_decode(html.split("const D=",1)[1])[0]
tiles=draft["tiles"]
edges={i:t["adj"] for i,t in enumerate(tiles)}
assert len(tiles)==324 and len(draft["provs"])==26
assert [tiles[i]["n"] for i in [6,11,69,5]]==["勒阿弗尔","巴黎","费康","鲁昂"]
assert len(route(edges,6,11))==8 and not route(edges,6,11,[69]) and route(edges,6,11,[5])
assert all(not route(edges,i,11) for i,t in enumerate(tiles) if t["p"]==25)
for blocked in [[],[69],[5]]:
    print("France draft blocked",blocked,"route",[f"R{i+1:03}" for i in route(edges,6,11,blocked)])
table("france-preview","临时ID 名称 试划省 省名 试验库存 陆邻 试划类型",[
    [f"R{i+1:03}",t["n"],f"P{t['p']+1:03}",draft["provs"][t["p"]],t["stock"],
     " ".join(f"R{j+1:03}" for j in t["adj"]),"港口试点" if i in (3,6,52) else "普通地块"]
    for i,t in enumerate(tiles)])

research=ROOT/"output/1936"
if (research/"china-points.json").exists() and (research/"viewer.json").exists():
    points=read(research/"china-points.json")["places"]
    viewer=read(research/"viewer.json")
    records=[]
    for area,name,_,_,ref,x,y,region,province in points:
        assert viewer["groups"][region]==province
        conflict=" ".join(p[1] for p in points if p[7]==region and p[1]!=name)
        sample=pick(world,x*2048/5632,(6+y*141/2048)*1024/180)
        records.append([area,name,f"R{region}",f"P{province}",viewer["zh"][viewer["owners"][region]],
                        conflict,sample," ".join(f"R{i}" for i in viewer["adj"][region]),ref])
    table("china-preview","区域 名称 试划块 试划省 研究层归属 同块冲突 全球底图采样 试划陆邻 资料编号",records)
    print("China draft",len(records),"points, collisions",[(r[1],r[5]) for r in records if r[5]],
          "samples",Counter(r[6] for r in records))
else:
    print("China draft unavailable: optional local research files missing")
# Optional read-only sampling of the independent 1936 research raster.
# Its integer IDs are not stable IDs of the production map or French preview.
if (research/"blocks.png").exists() and (research/"viewer.json").exists():
    try:
        from PIL import Image
    except ImportError:
        print("Optional 1936 sampling skipped: Pillow unavailable")
        raise SystemExit(0)
    viewer=read(research/"viewer.json")
    with Image.open(research/"blocks.png") as raster:
        assert raster.size==(5632,2048)
        def block(x,y):
            red,green,_=raster.getpixel((int(x),int(y)))
            return red*256+green
        trials=[]
        for p in atlas["places"]:
            x,y=p["anchor"]
            rid=block((180-.8+x/160)*5632/360,(84-52.47+y/256)*2048/141)
            trials.append((p,rid))
        results=[]
        for p,rid in trials:
            row=next(r for r in rows if r[1]==p["region"])
            conflicts=" ".join(q["base"] for q,r in trials if r==rid and r and p!=q)
            results.append([row[0],p["id"],p["region"],row[-2],f"R{rid}" if rid else "海面",
                            f"P{viewer['groups'][rid]}" if rid else "",viewer["zh"][viewer["owners"][rid]],
                            conflicts," ".join(f"R{j}" for j in viewer["adj"][rid])])
        table("north-preview","名称 旧地点ID 旧地块 全球底图采样 研究地块 研究省 研究层归属 同块地点 研究陆邻",results)
        print("1936 north samples",len(results),"water or shared",[(r[0],r[4],r[7]) for r in results if r[4]=="海面" or r[7]])
        if (research/"china-points.json").exists():
            for p in read(research/"china-points.json")["places"]:
                assert block(p[5],p[6])==p[7]
