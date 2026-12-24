// Brass relief shared with the round 31 design. Paths use a 40-unit grid.
import { Path2D } from '@napi-rs/canvas'
import { surface, paint } from './metal.mjs'

export function economyIcon(id) {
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
  const badge = (p, color = blue) => {
    stud(28, 26, 8, color)
    line(p, 2.2)
  }
  const down = 'M28 21v10m-4-4 4 4 4-4'
  const up = 'M28 31V21m-4 4 4-4 4 4'
  const plus = 'M23 26h10m-5-5v10', minus = 'M23 26h10'
  const check = 'M23 26l4 4 6-8'
  const crate = () => tile('M5 11H29V32H5Z','M8 14H26V29H8ZM9 28L25 15')
  const coin = () => { stud(16,18,12); stud(16,18,8,blue); plate('M16 13l4 5-4 5-4-5Z') }
  const drop = (x,y,r) => at(x,y,()=>{
    c.scale(r,r)
    plate('M0-15Q-23 14 0 15Q23 14 0-15Z',blue)
    line('M-6 3Q-6 8-1 10',2,silver)
  })
  const wheat = () => {
    line('M20 28V9',2)
    for (const y of [8,15]) at(20,y,()=>plate('M0 9Q-9 9-9 0Q-1 1 0 9Q9 9 9 0Q1 1 0 9Z'))
    plate('M20 3Q14 9 20 13Q26 9 20 3Z')
  }
  const loaf = () => tile('M4 24Q4 9 22 9Q36 9 36 24L32 30H8Z','M12 13l4 7m4-9 4 7m4-6 4 6M7 25h26')
  const can = () => {
    tile('M9 10Q20 3 31 10V30Q20 36 9 30Z','M10 16Q20 20 30 16M10 26Q20 30 30 26',silver)
    plate('M9 10Q20 3 31 10Q20 17 9 10Z',blue)
  }
  const fish = () => {
    plate('M4 20Q15 4 28 17L36 11V29L28 23Q15 36 4 20Z',silver)
    cut('M15 14Q20 20 15 26M10 19h1',2.4)
  }
  const rock = (fill) => tile('M4 25L11 11L22 7L31 13L36 28L22 33L9 31Z','M11 11L18 19L31 13M18 19L13 31M18 19L25 31',fill)
  const bar = (fill) => tile('M4 21L22 10H32L36 21L17 31H4Z','M4 21H15L32 10M15 21L17 31',fill)
  const gear = () => {
    for(let i=0;i<8;i++) at(20,20,()=>{c.rotate(i*Math.PI/4); line('M0-10V-14',5)})
    stud(20,20,11); stud(20,20,6,blue)
  }
  const bolt = 'M21 4H32L22 17H32L11 36L16 23H7Z'
  const people = () => {
    plate('M4 32Q4 20 16 20Q28 20 28 32Z')
    stud(16,12,7)
  }
  const truck = () => {
    tile('M4 10H22V16H30L36 23V28H4Z','M22 16V25M26 18V23H33')
    for(const x of [11,29]) stud(x,29,4,blue)
  }
  const hull = () => plate('M4 22H36L29 32H11Z')
  const rail = () => {
    for(const y of [9,16,23,30]) line('M6 '+y+'h28',3,silver)
    line('M14 5L10 35M26 5L30 35',3)
  }
  const icons = {
    grain_crate: ['Grain crate',()=>{wheat();tile('M5 19H35L32 34H8Z','M7 24H33M8 29H32M12 20V33M28 20V33')}],
    water: ['Fresh water',()=>drop(20,20,1)],
    flour: ['Flour',()=>tile('M13 5L27 5L24 12Q41 34 27 34H13Q0 34 16 12Z','M14 12H26M14 28L20 20L26 28Z',silver)],
    bread: ['Bread',loaf],
    canned: ['Canned food',can],
    meat: ['Meat',()=>{plate('M6 26Q2 8 17 7Q33 4 35 17Q36 27 23 27Q11 39 6 26Z',red);stud(24,16,5,silver)}],
    fish: ['Fish',fish],
    vegetables: ['Vegetables',()=>{tile('M5 35Q9 11 19 11L29 21Q29 29 5 35Z','M10 21l5 5m2-12 4 4',copper);line('M23 14L24 5M26 16L34 7M29 19H36',3)}],
    sugar: ['Sugar',()=>tile('M6 14L20 6L34 14V28L20 35L6 28Z','M6 14L20 21L34 14M20 21V34',silver)],
    salt: ['Salt',()=>{tile('M11 32L14 12H26L29 32Z','M13 27H27',silver);tile('M12 13Q12 3 20 4Q28 3 28 13Z','M17 9h1m4 0h1')}],
    cloth: ['Fabric',()=>{tile('M6 13L26 6Q36 6 34 17L14 26L19 33H7Z','M14 15L31 9',silver);stud(10,19,6,blue)}],
    clothing: ['Clothing',()=>tile('M5 11L14 6Q20 14 26 6L35 11V21H29V34H11V21H5Z','M20 12V33M13 18h4M23 18h4')],
    soap: ['Soap',()=>{plate('M5 23Q5 18 12 16L27 12Q35 11 35 20V25L13 32Q5 33 5 23Z',silver);cut('M7 23L13 25L33 18');stud(11,10,4);stud(21,6,2)}],
    medicine: ['Medicine',()=>{plate('M9 34Q3 30 6 23L22 6Q32 2 35 13L34 17L18 34Z',silver);plate('M6 23L14 15L26 26L18 34Q5 38 6 23Z',red)}],
    tools: ['Hand tools',()=>{line('M8 7L32 32M8 32L30 9',4);plate('M4 11L13 3L18 8L9 17ZM24 6L26 12L34 10Q35 20 23 18Q16 10 24 6Z',silver)}],
    goods: ['Household goods',()=>{line('M10 19Q20-5 30 19');tile('M4 16H36L31 32H9Z','M12 20l2 8m6-8v8m8-8-2 8')}],
    coal: ['Coal',()=>{rock(blue);line('M9 21L13 14L18 18',2,silver)}],
    ore: ['Iron ore',()=>rock(copper)],
    crude: ['Crude oil',()=>{can();drop(25,24,.73)}],
    fuel: ['Fuel',()=>{tile('M7 34V13L14 6H26V11H33V34Z','M15 10h8M12 16l15 14M27 16L12 30',copper);line('M29 6l5 3')}],
    rubber: ['Rubber',()=>{stud(20,20,15,blue);ring(20,20,8,2);cut('M20 6v5M20 29v5M6 20h5M29 20h5',3)}],
    wood: ['Logs',()=>{for(const [x,y] of [[12,26],[28,26],[20,13]]){stud(x,y,7,copper);ring(x,y,3,1.6)}}],
    bauxite: ['Bauxite',()=>{rock(silver);plate('M4 30L11 18L22 32Z',copper)}],
    copper: ['Copper',()=>{bar(copper);ring(27,26,7,4)}],
    steel: ['Steel',()=>bar(silver)],
    aluminum: ['Aluminium',()=>{bar(silver);at(0,-7,()=>bar(gold))}],
    cement: ['Cement',()=>tile('M8 5H32L30 15L32 34H8L10 15Z','M9 10H31M10 29H30M14 18h12v6H14Z',silver)],
    timber: ['Planks',()=>{for(const y of [0,8,16])at(0,y,()=>tile('M5 13L28 4H35V10L12 19H5Z','M5 13H12L35 4'))}],
    parts: ['Parts',gear],
    machines: ['Machinery',()=>{tile('M5 13H27V30H5Z','M10 17v9m5-9v9m5-9v9');stud(29,21,7,blue);line('M7 33h25M10 9h11')}],
    explosives: ['Explosives',()=>{line('M23 13Q23 4 33 6');for(const x of [6,15,24])at(x,0,()=>plate('M0 13H8V33H0Z',red));plate('M5 20H33V25H5Z')}],
    power: ['Power capacity',()=>plate(bolt)],
    stock: ['On hand',crate],
    inbound: ['Arrivals',()=>{crate();badge(down)}],
    outbound: ['Departures',()=>{crate();badge(up)}],
    transit: ['In transit',()=>{truck();line('M4 5h14M4 16h10M4 21h6',2,silver)}],
    loss: ['Transit loss',()=>{crate();badge('M24 22l8 8m0-8-8 8',red)}],
    demand: ['Demand',()=>{line('M5 27H20L30 19M6 33H23L35 23',3);line('M16 5V20M9 13L16 20L23 13',4)}],
    supply: ['Available',()=>{crate();badge(check)}],
    safety_stock: ['Reserve',()=>{crate();plate('M20 19L28 16L36 19Q36 32 28 35Q20 32 20 19Z',blue);line(check,2)}],
    load_weight: ['Payload',()=>{ring(20,11,6,4);tile('M10 15H30L36 33H4Z','M14 20h12M12 26h16')}],
    rail_capacity: ['Rail capacity',()=>{rail();badge(plus)}],
    road_capacity: ['Road capacity',()=>{truck();badge(plus)}],
    shipping: ['Sea capacity',()=>{plate('M8 22V13H14V7H22V13H29V22Z',silver);hull();badge(plus)}],
    import: ['Imports',()=>{line('M18 6H34V34H18',4);line('M5 20H25M17 12L25 20L17 28',4,silver)}],
    export: ['Exports',()=>{line('M18 6H34V34H18',4);line('M26 20H5M13 12L5 20L13 28',4,silver)}],
    price: ['Unit price',()=>{tile('M4 23L21 6H34V19L17 35Z','M12 21l7 7');stud(28,12,3,blue)}],
    aid: ['Foreign aid',()=>{plate('M4 17Q20-7 36 17Z',silver);line('M5 17L16 27M35 17L24 27M20 17V26',1.8);plate('M13 25H27V35H13Z',red);line('M20 27v6m-3-3h6',2)}],
    treasury: ['Treasury',()=>{tile('M5 5H35V34H5Z','M9 9H31V30H9Z');stud(19,19,8,blue);line('M19 14V24M14 19H24M31 17V23',2)}],
    revenue: ['Revenue',()=>{coin();badge(plus)}],
    expense: ['Spending',()=>{at(40,0,()=>{c.scale(-1,1);coin();badge(minus,red)})}],
    net: ['Daily balance',()=>{coin();badge('M23 24h10m-5-3v6m-5 3h10')}],
    runway: ['Days funded',()=>{coin();tile('M19 17H35L29 25L35 34H19L25 25Z','M23 20H31M23 31H31',silver)}],
    debt: ['Payables',()=>{tile('M6 5H26V32L21 29L16 32L11 29L6 32Z','M10 11h12M10 17h9M10 23h5',silver);badge(minus,red)}],
    residents: ['Residents',()=>{plate('M5 17L20 4L35 17V32H5Z',blue);at(10,10,()=>{c.scale(.64,.64);people()})}],
    children: ['Children',()=>{at(2,10,()=>{c.scale(.7,.7);people()});at(16,10,()=>{c.scale(.7,.7);people()});line('M16 8l4-4 4 4',2)}],
    working: ['Working age',()=>{people();badge(check)}],
    elderly: ['Seniors',()=>{people();line('M27 15Q35 10 33 20L30 34',3,silver);line('M10 9Q16 2 22 9',3,silver)}],
    workers: ['Employed',()=>{people();line('M6 12H26M9 11Q16-2 23 11',3,silver);badge(plus)}],
    unemployed: ['Unemployed',()=>{people();badge(minus,red)}],
    jobs: ['Vacancies',()=>{line('M12 13V7H25V13');tile('M4 13H33V31H4Z','M4 20H32M15 18v5h6v-5');badge(plus)}],
    manpower: ['Recruits',()=>{people();badge('M23 28l5-5 5 5')}],
    enlisted: ['Active duty',()=>{people();plate('M5 9L16 4L27 9L23 15H9Z',blue);line('M10 22L16 28L22 22',2,silver)}],
    displaced: ['Displaced',()=>{people();line('M22 25H35L30 19M35 25L30 31',3,silver)}],
  }
  function house() {
    plate('M7 16H33V33H7Z',blue)
    plate('M4 17L20 5L36 17Z')
    line('M5 34H35',2)
  }
  function works() {
    plate('M6 22V6H12L14 22Z',copper)
    plate('M4 33V20L16 12V20L26 12V20L36 12V33Z',blue)
    line('M8 25h4m5 0h4m5 0h4M5 32h30',2)
  }
  function mine() {
    plate('M5 33L14 7H26L35 33H26L20 16L14 33Z')
    cut('M10 26L25 10M15 10L30 26')
    line('M8 7H32')
  }
  function mark(draw,x=26,y=25,size=.56) {
    at(x,y,()=>{c.scale(size,size);c.translate(-20,-20);draw()})
  }
  function tower() {
    tile('M11 12H29V32H11Z','M15 14V31M20 14V31M25 14V31',silver)
    plate('M7 12L20 4L33 12Z')
    line('M8 33H32')
  }
  const plane = 'M20 4L23 8V16L35 23V27L23 23V29L28 34H12L17 29V23L5 27V23L17 16V8Z'
  const wave = () => line('M5 32Q10 28 15 32T25 32T35 32',2.5,silver)
  const anchor = () => {ring(20,9,5,3);line('M20 14V33M11 17H29M6 23Q20 42 34 23M6 29V23H12M28 23H34V29',3)}
  const target = () => {stud(20,20,14,blue);ring(20,20,9,2);stud(20,20,4,red)}
  const arch = () => plate('M4 33V20A16 16 0 0 1 36 20V33H28V20A8 8 0 0 0 12 20V33Z')
  const flask = () => {tile('M15 5H25L24 16L35 33H5L16 16Z','M11 26H29M14 21H26',silver);line('M13 5H27')}
  Object.assign(icons, {
    farm: ['Farm',()=>{mark(wheat,20,14,.8);line('M4 24H36M12 25L5 34M19 25L16 34M25 25L28 34M31 25L36 32')}],
    mill: ['Mill',()=>{tile('M10 34L15 14H25L30 34Z','M17 33V27H23V33');plate('M20 17L5 12L10 5L20 17L25 3L33 8L20 17L35 22L30 29L20 17L15 31L7 26Z',silver);stud(20,17,3,blue)}],
    granary: ['Granary',()=>{tower();mark(wheat,27,23,.65)}],
    warehouse: ['Warehouse',()=>{house();line('M11 31V21H29V31M12 26H28',2)}],
    fishery: ['Fishery',()=>{fish();wave();line('M7 10Q20 2 33 10',2)}],
    bakery: ['Bakery',()=>{house();mark(loaf,20,25,.8)}],
    cannery: ['Cannery',()=>{works();mark(can)}],
    textile: ['Textile mill',()=>{works();mark(icons.cloth[1],25,25,.66)}],
    cistern: ['Cistern',()=>{tile('M5 13H35L31 33H9Z','M8 19H32M10 29H30',silver);line('M4 12H36M14 7H26');drop(20,22,.72)}],
    nets: ['Dew nets',()=>{line('M5 5V34M35 5V34M6 8Q20 14 34 8M6 25Q20 31 34 25');line('M6 9L24 27M15 11L31 26M34 9L16 27M25 11L9 26',1.6,silver);drop(27,25,.65)}],
    well: ['Well',()=>{line('M9 13V30M31 13V30M20 13V23');plate('M4 14L20 4L36 14Z');tile('M6 23H34V34H6Z','M7 28H33M15 23V28M25 28V34',silver)}],
    pump: ['Pump house',()=>{house();line('M11 28V21H26V25H34',4,silver);drop(32,31,.29)}],
    coal_mine: ['Coal mine',()=>{mine();mark(icons.coal[1],25,26,.65)}],
    iron_mine: ['Iron mine',()=>{mine();mark(()=>bar(silver),24,26,.72)}],
    oil_well: ['Oil well',()=>{line('M6 34L15 12L24 34M10 26H19M5 8L34 14V21',3);drop(30,27,.54)}],
    quarry: ['Quarry',()=>{tile('M5 32V8H14V15H22V22H33V32Z','M9 12V29H29',silver);mark(()=>rock(gold),26,19,.6)}],
    sawmill: ['Sawmill',()=>{works();mark(icons.wood[1],25,25,.62)}],
    refinery: ['Refinery',()=>{tower();line('M5 31V8M35 31V16H28',3,copper);drop(22,24,.7)}],
    steelworks: ['Steelworks',()=>{works();mark(()=>bar(silver),23,25,.76)}],
    smelter: ['Aluminium works',()=>{works();tile('M14 22H34L30 33H18Z','M18 26H30',silver);line('M24 8V17L30 20',3,copper)}],
    cement_plant: ['Cement works',()=>{mark(tower,13,19,.93);mark(tower,27,21,.86)}],
    power_plant: ['Power station',()=>{works();mark(()=>plate(bolt),24,21,.88)}],
    machine_shop: ['Machine shop',()=>{works();mark(gear,24,24,.65)}],
    chemical: ['Chemical plant',()=>{works();mark(flask,25,22,.72)}],
    parts_factory: ['Parts factory',()=>{works();plate('M14 24L20 16H29L36 24L30 33H20Z',silver);stud(25,24,4,blue)}],
    arsenal: ['Arsenal',()=>{works();line('M16 32L32 16M16 16L32 32',4,silver)}],
    vehicle_plant: ['Vehicle works',()=>{works();mark(truck,24,25,.68)}],
    aircraft_plant: ['Aircraft works',()=>{works();mark(()=>plate(plane,silver),24,22,.72)}],
    bridge: ['Road bridge',()=>{line('M4 16H36M7 26V10M33 10V26M7 10Q20 22 33 10');wave()}],
    rail_bridge: ['Rail bridge',()=>{line('M4 21H36M8 27V21L16 8L24 21L32 8V27M8 8H32');wave()}],
    station: ['Station',()=>{house();stud(20,14,7,blue);line('M20 10V15H24M12 24V31M28 24V31',2)}],
    yard: ['Rail yard',()=>line('M6 5V34M6 25L18 13V5M6 34L29 11V5M18 34L35 17M28 34L35 27',3)],
    rail_track: ['Railway',rail],
    highway: ['Highway',()=>{plate('M15 5H25L36 34H4Z',blue);line('M20 8V11M20 16V20M20 26V32',2.5,silver)}],
    tunnel: ['Tunnel',()=>{arch();line('M16 33L19 23M24 33L21 23',2,silver)}],
    dock: ['Pier',()=>{line('M4 14H36M8 9V27M20 9V27M32 9V27M8 25L20 15L32 25');wave()}],
    port: ['Trade port',()=>{line('M9 30V7H34M10 19L24 7M30 7V16');mark(crate,29,21,.53);wave()}],
    shipyard: ['Shipyard',()=>{line('M5 7V34H35V7M10 9H30');mark(hull,20,18,.73);line('M20 10V15H27',2)}],
    depot: ['Freight hub',()=>{line('M6 6L34 34M6 34L34 6',4);mark(crate,21,19,.85)}],
    repair_yard: ['Repair yard',()=>{house();mark(icons.tools[1],20,24,.68)}],
    barracks: ['Barracks',()=>{tile('M4 32L16 12H26L36 32Z','M16 12L26 32M10 32L16 23L21 32');line('M16 12V4H28L24 8H17',2,red)}],
    range: ['Training range',target],
    fort: ['Fortress',()=>tile('M5 33V7H11V13H17V7H23V13H29V7H35V33Z','M14 32V23Q20 16 26 23V32M9 18V23M31 18V23')],
    bunker: ['Bunker',()=>{tile('M4 29L9 14L15 10H25L31 14L36 29Z','M12 19H28',silver);line('M4 32H36')}],
    airfield: ['Airfield',()=>{line('M6 6V15M6 27V34M34 6V15M34 27V34',2,silver);plate(plane)}],
    hangar: ['Hangar',()=>{arch();mark(()=>plate(plane,silver),20,24,.59)}],
    naval_base: ['Naval base',anchor],
    radar_station: ['Radar station',()=>{plate('M5 9L30 27Q7 35 5 9Z',silver);line('M16 26L11 34H27L21 27M17 17L24 9M26 5Q35 6 35 16M25 10Q30 11 30 15',2.4)}],
    ammo_dump: ['Ammo depot',()=>{house();for(const x of [13,20,27])at(x,0,()=>plate('M-2 31V24L0 20L2 24V31Z',copper))}],
    field_hospital: ['Field hospital',()=>{house();stud(20,23,10,red);line('M20 17V29M14 23H26',4,silver)}],
    institute: ['Institute',()=>{house();mark(flask,20,23,.65)}],
    proving_ground: ['Test range',()=>{mark(target,15,16,.8);line('M9 31H34M19 27L35 11M28 11H35V18',3,silver)}],
  })
  const [english, draw] = icons[id]
  // Leave room for the bevel and the shadow at all three sampling sizes.
  at(1.6,1.6,()=>{c.scale(.92,.92);draw()})
  const out = surface(80,80)
  out.drawImage(c.canvas,0,0,80,80)
  return { english, bitmap: out.canvas }
}
