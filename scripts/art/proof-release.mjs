import opentype from 'opentype.js'
import { GlobalFonts, loadImage } from '@napi-rs/canvas'
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { json, rows, sha, layout } from './check.mjs'
import { surface } from './metal.mjs'
import { drawComponent } from './slices.mjs'
import { drawMap } from './map-scene.mjs'

const root = process.argv[2],
  groups = json(root + '/groups.json')
const out = root + '/proofs/'
mkdirSync(out, { recursive: true })
assert.ok(GlobalFonts.registerFromPath('art/round27/' + layout.font, 'HanProof'))
const font = opentype.loadSync('art/round27/' + layout.font)
const spec = json('art/round29/layout.json').items
const event = json('packs/ember.isles/cistern.json').rules.events[0]
const english = json('art/round35/art.isles/en.json')
const data = {},
  report = {},
  frames = {}
for (const r of rows('register').filter((r) => r.状态 === '已验收')) {
  const key = r.资源键.split(':')[1]
  if (r.交付轮次 === '35' || r.交付轮次 === '28') data[key] = await loadImage(r.成品路径)
  else data[key] = r.成品路径
}
for (const k of Object.values(spec.action_button.states)) data[k] = 'art/round29/art.ui/' + k + '.png'

// Each line is an icon, a localized label and its value in the mock session.
const pages = [
  [
    '37-menu',
    'menu_scene',
    '战略指挥室|Command room',
    [
      'new_game 新游戏|New game',
      'continue_game 继续游戏|Continue',
      'load 读取存档|Load game',
      'browse_room 多人大厅|Multiplayer',
      'settings 设置|Settings',
    ],
  ],
  [
    '37-profile',
    'scenario_scene',
    '配置与剧本|Profiles & scenarios',
    [
      'profile 当前配置|Active profile|01',
      'enable 已启用|Enabled|ember.isles',
      'scenario 北海|North Sea|1939.09.01',
      'scenario 余烬群岛|Ember Isles|1887.04.01',
      'profile_apply 应用配置|Apply profile',
    ],
  ],
  [
    '37-country',
    'country_scene',
    '选择国家|Choose a country',
    ['country 极光|Aurora', 'country 玄岩|Basalt', 'country 珊瑚|Coral', 'new_game 开始新游戏|Start game'],
  ],
  [
    '37-save',
    'menu_scene',
    '存档管理|Saved games',
    [
      'autosave 自动存档|Autosave|1887.04.03',
      'save 写入槽位|Save to slot|02',
      'load 读取槽位|Load slot|01',
      'backup 保留备份|Keep backup|01.bak',
    ],
  ],
  [
    '37-conflict',
    'scenario_scene',
    '无法开局|Cannot start',
    [
      'missing 缺少内容|Missing|ember.isles',
      'version 所需版本|Required|1.0.0',
      'conflict 已装版本冲突|Conflict|art.ui 0.28.0',
      'dependency 需要|Required|art.ui 0.29.0',
      'back 返回配置|Edit profile',
    ],
  ],
  [
    '39-state',
    'civic',
    '政治与预算|Government & budget',
    [
      'politics 政治支持|Support|72%',
      'residents 总人口|Population|99,999,999',
      'revenue 税收|Tax|+42,000',
      'expense 财政支出|Expenses|−49,500',
      'budget 预算差额|Balance|−7,500',
    ],
  ],
  [
    '39-production',
    'industry',
    '生产与建筑|Production & construction',
    [
      'build 施工队列|Build queue|02 / 04',
      'well 水井|Well|75%',
      'cistern 蓄水池|Cistern|0%',
      'industry 生产|Output|+24 / d',
      'water 库存|Stock|999,999,999',
    ],
  ],
  [
    '39-research',
    'industry',
    '研究树|Research tree',
    [
      'industrial_methods 工业方法|Industry|100%',
      'rolling ├ 轧制|├ Rolling|64%',
      'assembly └ 装配|└ Assembly|0%',
      'labs 实验室加成|Lab bonus|+20%',
      'research 每日进度|Daily gain|10 × 1.2 = 12',
    ],
  ],
  [
    '40-land',
    'vehicles',
    '陆军编制|Army roster',
    [
      'division 第三师|3rd Division',
      'infantry 步兵营|Infantry|6',
      'light_armor 轻装甲营|Light armor|2',
      'attack 进攻命令|Attack|06:00',
    ],
  ],
  [
    '40-sea',
    'ships',
    '舰队编制|Fleet roster',
    [
      'fleet 第一舰队|1st Fleet',
      'cruiser 巡洋舰|Cruisers|2',
      'destroyer 驱逐舰|Destroyers|8',
      'escort 护航命令|Escort|08:00',
    ],
  ],
  [
    '40-air',
    'aircraft',
    '航空编制|Air wing',
    [
      'wing 第二联队|2nd Wing',
      'intercept 截击|Intercept|24',
      'recon 侦察|Recon|4',
      'air_support 空中支援|Air support|14:00',
    ],
  ],
  [
    '40-battle',
    'reports',
    '战斗与补给|Battle & supply',
    [
      'engaging 交战兵力|Engaged|12,840',
      'cut 补给线中断|Route cut|A → B',
      'low_supply 补给率|Supply|18%',
      'reroute 改道|Reroute|A → C → B',
      'victory 战果|Victory|+1',
    ],
  ],
  [
    '41-cabinet',
    'civic',
    '内阁与外交|Cabinet & diplomacy',
    [
      'cabinet 外交部长|Foreign minister|M. Vale',
      'diplomacy 谈判|Talks|Coral',
      'propose 互助提案|Aid pact|+40',
      'delegate 授权运输|Delegate freight|AI',
      'takeover 接管运输|Take control',
    ],
  ],
  ['41-water', 'civic', '雾港议案|Mist Harbor', []],
  [
    '42-lobby',
    'lobby_scene',
    '多人大厅|Multiplayer lobby',
    [
      'host 创建房间|Host room',
      'browse_room 群岛房间|Isles room|1 / 3',
      'sync 延迟|Latency|32 ms',
      'enter_room 加入房间|Join room',
    ],
  ],
  [
    '42-room',
    'lobby_scene',
    '房间席位|Room seats',
    [
      'claim_seat 选择席位|Claim seat|02',
      'host 房主|Host|Aurora',
      'ready 已准备|Ready|Basalt',
      'pending 等待中|Waiting|Coral',
      'cancel_ready 取消准备|Unready',
    ],
  ],
  [
    '42-recover',
    'lobby_scene',
    '连接恢复|Connection recovery',
    [
      'disconnect 连接中断|Disconnected|12:04',
      'mismatch 内容不符|Mismatch|ember.isles',
      'version 本地与房主|Local / host|0.9 / 1.0',
      'reconnect 重新连接|Reconnect|12:06',
      'sync 恢复检查点|Restore|100%',
    ],
  ],
]
const art = {
  '40-land': 'light_tank',
  '40-sea': 'cruiser_ship',
  '40-air': 'fighter',
  '40-battle': 'battlefield',
  '41-water': 'water_supply',
  '39-production': 'workshop',
  '39-state': 'council',
  '39-research': 'workshop',
}
for (const name of ['base', 'channel', 'isles'])
  for (const [zoom, z] of [
    ['far', 0.68],
    ['mid', 1],
    ['near', 1.78],
  ])
    pages.push([
      '38-' + name + '-' + zoom,
      'civic',
      { base: '普通剧本|Base', channel: '北海|North Sea', isles: '余烬群岛|Ember Isles' }[name],
      [],
      name,
      z,
    ])
const need = new Set([
  'modal_frame',
  'resource_bar',
  'action_button',
  'action_button_selected',
  'flag_frame',
  'person_silhouette',
  'search_field',
  'layers',
  'minimap',
  'viewport',
  'place_label',
  'pause',
  'speed_high',
  'grain_crate',
  'water',
  'infantry',
  'population',
  'political',
  'transport',
  ...Object.values(art),
])
for (const [, , , lines] of pages) for (const line of lines) need.add(line.split(' ')[0])
for (const k of need) {
  assert.ok(data[k], k)
  if (typeof data[k] === 'string') data[k] = await loadImage(data[k])
}
pages.sort(([a], [b]) => a.localeCompare(b, 'en'))
const overview = surface(4 * 400, 7 * 225)
for (const [id, scene, title, lines, name = 'isles', zoom] of pages) {
  const group = name + '-' + scene,
    used = new Set()
  const a = new Proxy(data, {
    get(target, k) {
      assert.ok(groups[group].assets.includes('art.core:' + k), group + ' missing ' + k)
      used.add(k)
      return target[k]
    },
  })
  for (const en of [false, true])
    for (const scale of [1, 1.5, 2]) {
      const c = surface(1280, 720, scale)
      const local = (s) => s.split('|')[+en]
      function text(s, x, y, w, size = 20, color = '#ffedc9', max = 1) {
        for (const glyph of s) assert.ok(font.charToGlyphIndex(glyph), s)
        c.font = size + 'px HanProof'
        c.textBaseline = 'middle'
        c.textAlign = 'center'
        c.fillStyle = color
        const parts = ['']
        for (const token of s.match(/[A-Za-z0-9]+\s*|./gu)) {
          if (c.measureText(parts.at(-1) + token).width > w) parts.push('')
          parts[parts.length - 1] += token
        }
        assert.ok(parts.length <= max && parts.every((t) => t && c.measureText(t).width <= w), id + ' ' + s)
        parts.forEach((p, i) => c.fillText(p, x, y + (i - (parts.length - 1) / 2) * (size + 5)))
      }
      function stamp(k, x, y, w, h = w) {
        c.drawImage(a[k], x - w / 2, y - h / 2, w, h)
      }
      function fit(k, x, y, w, h) {
        const img = a[k],
          f = Math.min(w / img.width, h / img.height)
        stamp(k, x, y, img.width * f, img.height * f)
      }
      function box(k, ...args) {
        drawComponent(c, a[k], spec[k.replace('_selected', '')], ...args)
      }
      if (scene.endsWith('_scene')) stamp(scene, 640, 360, 1280, 720)
      else if (['vehicles', 'ships', 'aircraft'].includes(scene))
        stamp('loading_factory', 640, 360, 1280, 720)
      else drawMap(c, a, stamp, name === 'isles', zoom ?? 1)
      // Capture terrain before UI so the minimap cannot contain its own controls.
      const mini = zoom && surface(220, 124)
      if (mini) mini.drawImage(c.canvas, 0, 0, 220, 124)
      box('resource_bar', -3, -3, 1286, 63)
      fit('crest', 42, 28, 46, 46)
      text(local(title), 275, 27, 410, 23, '#ffda92')
      if (zoom) {
        fit(name === 'isles' ? 'water' : 'grain_crate', 543, 28, 39, 39)
        text('999,999,999', 650, 27, 165)
        text({ isles: '1887.04.01', channel: '1939.09.01', base: '1936.02.26' }[name], 961, 27, 200)
        fit('pause', 1130, 28, 40, 40)
        fit('speed_high', 1206, 28, 40, 40)
        box('modal_frame', 24, 90, 300, 338)
        box('search_field', 44, 114, 260, 56)
        const place = local({ base: '磨坊|Mill', channel: '里尔|Lille', isles: '雾港|Mist Harbor' }[name])
        text(place, 184, 141, 180)
        for (const [i, k] of ['political', 'population', 'transport'].entries()) {
          box(i === 2 ? 'action_button_selected' : 'action_button', 44, 188 + i * 72, 260, 64)
          fit(k, 88, 219 + i * 72, 36, 36)
          text(local(['政治|Political', '人口|Population', '运输|Transport'][i]), 197, 219 + i * 72, 165)
        }
        box('place_label', 752, 362 + 62 * zoom, 166, 48)
        text(place, 835, 385 + 62 * zoom, 146)
        fit('infantry', 835, 362 - 70 * zoom, 94, 60)
        box('minimap', 1010, 544, 250, 154)
        c.drawImage(mini.canvas, 1025, 559, 220, 124)
        box('viewport', 1168 - 41 / zoom, 616 - 29 / zoom, 82 / zoom, 58 / zoom)
        box('place_label', 36, 630, 160, 52)
        fit('layers', 73, 655, 33, 33)
        text(Math.round(zoom * 100) + '%', 136, 655, 78)
      } else {
        text('IF ENGINE     /     ' + id.slice(0, 2), 1110, 27, 260, 17, '#ebc588')
        box('modal_frame', 45, 97, 534, 562)
        if (id === '41-water') {
          text(en ? english[event.id] : event.title, 312, 165, 456, 22, '#ffda92', 2)
          fit('water_supply', 312, 293, 390, 162)
          event.options.forEach((o, i) => {
            box(i ? 'action_button' : 'action_button_selected', 76, 395 + i * 110, 472, 100)
            text(en ? english[o.id] : o.title, 312, 444 + i * 110, 420, 18, '#fff0ca', 3)
          })
        } else {
          if (id === '37-menu') fit(en ? 'wordmark_en' : 'wordmark_zh', 312, 169, 412, 88)
          else text(local(title), 312, 166, 454, 26, '#ffda92')
          lines.forEach((line, i) => {
            const split = line.indexOf(' '),
              k = line.slice(0, split),
              values = line.slice(split + 1).split('|')
            const y = 223 + i * 81
            box(i ? 'action_button' : 'action_button_selected', 77, y, 470, 73)
            fit(k, 126, y + 36, 44, 44)
            text(values[+en], values[2] ? 258 : 339, y + 35, values[2] ? 198 : 353, 19)
            if (values[2]) text(values[2], 442, y + 35, 169, 18, '#e8bf77')
          })
          if (art[id]) {
            box('modal_frame', 640, 193, 580, 333)
            fit(art[id], 930, 360, 530, 280)
          }
          if (id === '41-cabinet') {
            box('modal_frame', 774, 173, 274, 374)
            fit('person_silhouette', 911, 335, 210, 262)
            text('M. Vale', 911, 493, 218)
          }
          if (id === '37-country') {
            const key = 'ember.isles:aurora'
            assert.ok(json('packs/ember.isles/isles.json').countries.includes(key))
            const hue = [...key].reduce((n, ch) => (n * 31 + ch.charCodeAt(0)) % 360, 0)
            c.fillStyle = 'hsl(' + hue + ',42%,27%)'
            c.fillRect(768, 242, 300, 200)
            c.fillStyle = '#dab369'
            c.fillRect(768, 320, 300, 44)
            box('flag_frame', 758, 232, 320, 220)
            box('place_label', 798, 472, 240, 58)
            text(local('极光|Aurora'), 918, 500, 208)
          }
        }
      }
      const file = id + '-' + (en ? 'en-GB' : 'zh-CN') + '-' + scale * 720 + '.png'
      writeFileSync(out + file, c.canvas.toBuffer('image/png'))
      frames[file] = sha(out + file)
      const index = Object.keys(report).length
      if (scale === 1 && en === !!(index % 2))
        overview.drawImage(c.canvas, (index % 4) * 400, Math.floor(index / 4) * 225, 400, 225)
    }
  report[id] = { group, keys: [...used].sort() }
  console.log(id)
}
assert.equal(Object.keys(frames).length, 156)
for (const g of Object.values(groups)) delete g.assets
writeFileSync(root + '/overview.png', overview.canvas.toBuffer('image/png'))
writeFileSync(root + '/report.json', JSON.stringify({ groups, report, frames }, null, 2) + '\n')
