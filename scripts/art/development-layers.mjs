// Brass relief shared with the round 31 design. Paths use a 40-unit grid.
import { Path2D } from '@napi-rs/canvas'
import { surface, paint } from './metal.mjs'

export function developmentIcon(id, batch) {
  const c = surface(40, 40, 10)
  function metal(stops) {
    const g = c.createLinearGradient(10, 3, 21, 36)
    stops.forEach((color, i) => g.addColorStop(i / (stops.length - 1), color))
    return g
  }
  const gold = metal(['#bb8444', '#fff0bd', '#f2c987', '#ba7d40', '#f8d58d', '#9c5d2d'])
  const blue = metal(['#131d2a', '#3d5264', '#102433', '#223549'])
  const red = metal(['#8a261c', '#d45744', '#661614', '#b13c2e'])
  const dark = '#211508', light = '#fff2c7'
  function at(x, y, draw) {
    c.save()
    c.translate(x, y)
    draw()
    c.restore()
  }
  function plate(d, fill = gold) {
    at(0.32, 0.8, () => paint(c, d, dark, dark, 2.3))
    paint(c, d, fill, fill === gold ? dark : gold, 1.55)
    at(-0.18, -0.35, () => paint(c, d, null, light, 0.64))
  }
  function line(d, w = 2.7, color = gold) {
    at(0.27, 0.58, () => paint(c, d, null, dark, w + 1.55))
    paint(c, d, null, dark, w + 1.1)
    paint(c, d, null, color, w)
    at(-0.15 * w, -0.22 * w, () => paint(c, d, null, color === red ? '#ffb38e' : light, w * 0.26))
  }
  const cut = (d, w = 1.7) => paint(c, d, null, dark, w)
  function circle(x, y, r) {
    const p = new Path2D()
    p.arc(x, y, r, 0, Math.PI * 2)
    return p
  }
  const stud = (x, y, r, fill) => plate(circle(x, y, r), fill)
  const ring = (x, y, r, w) => line(circle(x, y, r), w)
  const silver = metal(['#7895a4','#f7fbff','#8aa8b8','#e2edf0'])
  const copper = metal(['#a54225','#ffd394','#bf5430','#ffb179'])
  const tile = (p, detail, fill = gold) => {
    plate(p, fill)
    if (detail) cut(detail)
  }
  const target = () => {ring(20,18,11); line('M20 3V12M20 24V33M5 18H14M26 18H35',2);stud(20,18,3,red)}
  const shield = () => plate('M20 3L34 8Q34 27 20 34Q6 27 6 8Z',blue)
  const plane = () => plate('M18 6Q20 0 22 6L23 14L36 21V24L23 21L22 28L27 31V33L20 32L13 33V31L18 28L17 21L4 24V21L17 14Z',silver)
  const hull = () => tile('M3 18H37L30 29H10Z','M10 23H30')
  const crate = () => tile('M7 6H33V31H7Z','M10 9L30 28M10 28L30 9M7 12H33M7 25H33')
  const works = () => tile('M4 32V16L14 10V16L24 10V16H28V4H34L36 32Z','M10 22V26M17 22V26M24 22V26')
  const cross = () => plate('M16 6H24V14H32V22H24V30H16V22H8V14H16Z',silver)
  const star = () => plate('M20 5L24 14L34 15L26 22L29 32L20 26L11 32L14 22L6 15L16 14Z')
  const check = () => line('M10 18L17 25L31 10',4)
  const rise = () => line('M6 26L17 15L23 20L35 6H26M35 6V15',3,silver)
  const linked = () => {ring(13,18,9,4);ring(27,18,9,4)}
  const road = () => {plate('M15 4H25L36 32H4Z',blue);line('M20 7V12M20 17V21M20 27V31',2)}
  const tower = () => line('M11 32L20 9L29 32M14 25H26M17 19H23')
  const waves = () => line('M12 5Q6 11 12 17M28 5Q34 11 28 17M7 2Q-1 11 7 20M33 2Q41 11 33 20',2)
  const gear = () => {for(let i=0;i<8;i++)at(20,18,()=>{c.rotate(i*Math.PI/4);line('M0 10V14',5)});ring(20,18,10,5);stud(20,18,4,silver)}
  const arrow = () => line('M20 30V6M9 17L20 6L31 17',4)
  const book = () => tile('M7 4H33V32H7Z','M13 4V32M18 10H28M18 16H28M18 22H25')
  const icons = {
    industrial_methods: ['Industrial methods',1,()=>{works();at(15,10,()=>{c.scale(.58,.58);gear()})}],
    rolling: ['Rolling mills',2,()=>{for(const y of [10,26]){plate('M9 '+(y-6)+'h21v12H9Z');stud(10,y,6,silver);stud(10,y,2,blue)}line('M3 18H36',2)}],
    assembly: ['Assembly line',2,()=>{plate('M4 21H36V31H4Z',blue);for(const x of [10,20,30])stud(x,26,3);plate('M6 9H17V18H6ZM22 5H34V18H22Z')}],
    tooling: ['Machine tools',3,()=>{tile('M5 32V4H31V12H14V26H35V32Z','M9 9V25');plate('M21 12H30L26 23Z',silver)}],
    standard_parts: ['Standard parts',1,()=>{for(const x of [11,28])at(x,0,()=>tile('M-7 6H7V13H4V30H-4V13H-7Z','M-4 20L4 17M-4 25L4 22M-4 30L4 27'))}],
    electric: ['Grid control',3,()=>{ring(20,18,14,2);plate('M23 2L9 21H18L15 34L31 14H21Z')}],
    fertilizer: ['Fertiliser',1,()=>{line('M20 33V10');plate('M20 23Q3 22 4 7Q20 9 20 23M20 16Q20 3 36 3Q34 16 20 16');line('M5 32Q20 24 35 32')}],
    preservation: ['Food storage',2,()=>{tile('M10 5H30V10L33 14V31H7V14L10 10Z','M10 10H30M7 16H33M7 26H33');stud(20,21,4,red)}],
    sanitation: ['Public health',1,()=>{stud(20,18,15,blue);cross()}],
    filtration: ['Water filters',3,()=>{tile('M4 5H36L23 21H17Z','M9 10H31M13 15H27');plate('M20 23Q9 34 20 34Q31 34 20 23',silver)}],
    infantry_drill: ['Infantry drill',1,()=>line('M6 16L20 5L34 16M6 29L20 18L34 29',5)],
    field_gun: ['Field guns',1,()=>{line('M4 31L16 21L35 7',6);ring(16,24,8,4);stud(16,24,2)}],
    barrage: ['Artillery spotting',2,()=>{plate('M5 23L11 6H17L19 23H21L23 6H29L35 23Z');for(const x of [12,28])stud(x,24,7,blue)}],
    anti_armor: ['Anti-armour',3,()=>{shield();line('M4 5L27 27M27 17V27H17',4,silver)}],
    armor_layout: ['Armour layout',2,()=>{for(const y of [16,9,2])at(0,y,()=>plate('M3 8L20 1L37 8L20 15Z'))}],
    mobility: ['Mechanisation',3,()=>{plate('M3 18H37L31 30H9Z',blue);for(const x of [12,20,28])stud(x,24,3);line('M6 10H32L26 4M32 10L26 16')}],
    trenches: ['Fortifications',1,()=>tile('M4 31V6H11V14H17V6H23V14H29V6H36V31Z','M4 21H36M15 31V25H25V31')],
    field_care: ['Field care',2,()=>{shield();at(5,3,()=>{c.scale(.75,.75);cross()})}],
    hull: ['Hull structure',1,()=>{hull();line('M20 4V29M8 9L20 14L32 9')}],
    turbine: ['Ship turbines',2,()=>{for(let i=0;i<3;i++)at(20,18,()=>{c.rotate(i*2*Math.PI/3);plate('M0 0Q-14 -16 2 -15Q11 -13 0 0')});stud(20,18,4,silver)}],
    fire_control: ['Naval gunnery',3,()=>{hull();line('M13 18L28 4M21 18L36 4',4)}],
    sonar: ['Sonar',2,()=>{for(const r of [7,14])ring(20,18,r,2);line('M20 18L33 6');stud(20,18,3)}],
    convoy: ['Convoy escort',3,()=>{for(const [x,y] of [[10,-2],[0,10],[20,10]])at(x,y,()=>{c.scale(.5,.7);hull();line('M20 16V7')})}],
    drydock: ['Drydocks',1,()=>{line('M3 10V32H37V10',3,silver);at(4,-2,()=>{c.scale(.8,1);hull()})}],
    airframe: ['Airframes',1,plane],
    engines: ['Aero engines',2,()=>{ring(20,18,14);line('M12 7L28 29M9 26L31 10',5);stud(20,18,5,blue)}],
    navigation: ['Air navigation',1,()=>{ring(20,18,14,2);tile('M30 4L24 23L10 32L16 13Z','M16 13L24 23')}],
    interception: ['Interception',3,()=>{plane();line('M4 13L12 5M28 5L36 13',3)}],
    bombing: ['Bomb sights',2,target],
    air_support: ['Close support',3,()=>{at(40,27,()=>{c.scale(-1,-.8);plane()});line('M5 31H35')}],
    packing: ['Cargo standards',1,crate],
    switching: ['Rail interlocks',2,()=>{line('M9 32V4M9 28L32 5',4);line('M4 7H14M4 15H14M4 23H14M19 11L27 19M26 4L34 12',2,silver)}],
    trucking: ['Motor columns',2,()=>{plate('M3 7H23V13H31L37 22V27H3Z');cut('M23 13V26M28 16V21H35');for(const x of [10,29])stud(x,28,5,blue)}],
    cold_chain: ['Cold chain',3,()=>{for(let i=0;i<6;i++)at(20,18,()=>{c.rotate(i*Math.PI/3);line('M0 0V15M-4 10L0 6L4 10',2,silver)})}],
    radio: ['Radio',1,()=>{tower();waves();stud(20,10,4)}],
    telephone: ['Field telephones',1,()=>{plate('M3 15V8Q20 -1 37 8V15H28V10H12V15Z');plate('M6 32L12 17H28L34 32Z');stud(20,25,5,blue)}],
    relay: ['Signal relays',3,()=>{tower();plate('M7 4Q8 25 29 15Z',silver);line('M18 10L28 3')}],
    registry: ['Civil registry',1,book],
    accounts: ['Budget audits',2,()=>{book();ring(24,19,8,3);line('M30 25L36 31',4)}],
    planning: ['Scheduling',3,()=>{tile('M5 7H35V31H5Z','M5 14H35M12 19H16M22 19H28M12 25H23');line('M12 3V10M28 3V10',4)}],
    coordination: ['Coordination',1,()=>{line('M6 27V18H34V27M20 27V9');for(const x of [6,20,34])stud(x,28,4);stud(20,8,6,silver)}],
    unity: ['Consensus',2,()=>{for(const x of [8,32])stud(x,12,5);plate('M2 29Q8 9 20 25Q32 9 38 29Z');stud(20,9,6,silver);plate('M10 32Q20 3 30 32Z',silver)}],
    cabinet_stability: ['Stable cabinet',2,()=>{plate('M3 13L20 3L37 13Z');line('M5 31H35M10 17V28M20 17V28M30 17V28',4)}],
    authority: ['Civil authority',1,()=>{ring(12,11,8,5);line('M18 17L33 32M30 29L35 24M24 23L29 18',4)}],
    emergency: ['Emergency rule',3,()=>{plate('M20 2L38 32H2Z',red);line('M20 12V21',4);stud(20,27,2)}],
    recovery: ['Reconstruction',3,()=>{plate('M5 17L20 4L35 17V32H5Z',blue);rise()}],
    balance: ['Fiscal balance',1,()=>{line('M20 4V31M12 31H28M5 10H35');for(const x of [9,31])at(x,0,()=>{line('M-7 23L0 10L7 23',1.7);plate('M-7 23H7Q0 35 -7 23')})}],
    employment: ['More jobs',1,()=>{line('M8 30L27 11',5);plate('M13 7L18 2L36 18L30 24Z');line('M6 6L31 31',3,silver)}],
    expand_industry: ['Industrial growth',2,()=>{works();rise()}],
    self_supply: ['Self-sufficiency',2,()=>{crate();check()}],
    labs: ['Research labs',2,()=>tile('M13 4H27V8H24V15L35 31H5L16 15V8H13Z','M12 22H28M18 26H21')],
    innovation: ['Technology access',3,()=>{plate('M14 25C14 20 8 19 8 13A12 11 0 1 1 32 13C32 19 26 20 26 25Z');cut('M20 25V17L15 12M20 17L25 12');line('M15 31H25',4)}],
    border_defense: ['Border guards',1,()=>{shield();line('M11 14H29M14 11V22M20 11V27M26 11V22',2)}],
    readiness: ['Mobilisation',2,()=>{shield();arrow()}],
    sea_control: ['Sea control',3,()=>{ring(20,8,5);line('M20 13V32M11 15H29M4 20Q20 42 36 20M4 26V20H10M30 20H36V26',3)}],
    air_defense: ['Air defence',2,()=>{shield();at(6,4,()=>{c.scale(.7,.7);plane()})}],
    combined: ['Joint exercises',3,()=>{line('M6 5L34 31M34 5L6 31',4,silver);star()}],
    neutrality: ['Neutrality',1,()=>{shield();line('M12 17H28',5,silver)}],
    alliance: ['Alliance',2,linked],
    partnership: ['Joint projects',3,()=>{linked();line('M3 13L20 3L37 13M5 32H35',3,silver)}],
    reserve_goal: ['Stockpiles',1,()=>{for(const [x,y] of [[0,15],[19,15],[10,0]])at(x,y,()=>{c.scale(.53,.53);crate()})}],
    connect: ['Open corridor',2,road],
    hold: ['Hold the hub',2,()=>{shield();stud(20,17,8);stud(20,17,3,blue)}],
    secure: ['Supply security',3,()=>{shield();check()}],
  }
  const [english,tier,draw] = icons[id]
  const goal = batch.startsWith('A14')
  const branch = Number(batch.at(-1))
  const enamel = [null,'#663829','#54582e','#193e60','#44636f','#503654'][branch]
  at(4,1.8,()=>{c.scale(.8,.8);draw()})
  // A square rail for technologies, a folded ribbon for objectives.
  plate(goal ? 'M4 30H36L33 33L36 36H4L7 33Z' : 'M5 30H35V36H5Z',enamel)
  for(let i=0;i<tier;i++) at(20+(i-(tier-1)/2)*7,33,()=>{
    paint(c,goal ? 'M0 -2.6L3 0L0 2.6L-3 0Z' : 'M-2 -2H2V2H-2Z',light,dark,.7)
  })
  const out = surface(80,80)
  out.drawImage(c.canvas,0,0,80,80)
  return { english, tier, bitmap: out.canvas }
}

