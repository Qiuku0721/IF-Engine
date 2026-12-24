import { surface, paint, disc } from './metal.mjs'

// The marks occupy a 40-unit square. Raised brass over a dark bevel.
const cross = 'M8 10L32 27M8 27L32 10'
const track = 'M12 13H28A7 7 0 0 1 28 27H12A7 7 0 0 1 12 13Z'
const anchor = 'M20 8V32M13 14H27M7 22Q20 42 33 22M7 27V22H12M28 22H33V27'
const chute = 'M6 18A14 12 0 0 1 34 18ZM7 18L20 31L33 18M20 18V31'
const chevron = 'M7 22L20 10L33 22'
const hull = 'M5 23H35L29 30H11Z'
const plane = 'M20 6V33M6 22L20 16L34 22M15 33L20 30L25 33'
const marks = {
  motorized:[cross,[[11,32],[29,32]]],
  mechanized:[track+'M12 14L28 26M12 26L28 14'],
  mountain:['M5 30L16 8L23 22L28 14L36 30ZM12 16H20'],
  marines:[anchor,[[20,7]]], airborne:[chute],
  cavalry:['M6 10H34V30H6ZM6 30L34 10'],
  light_armor:[track], heavy_armor:[track+'M11 20H29M15 7H25M15 33H25'],
  artillery:['M6 10H34V30H6Z',[[20,20,5]]],
  antitank:['M5 30L20 8L35 30M20 8V31'],
  antiair:['M5 26Q20 4 35 26M20 30V6M15 11L20 6L25 11'],
  engineer:['M6 9V31H34V9M6 17H34M14 17V9M26 17V9M15 31V24H25V31'],
  scouts:['M4 20Q20 -1 36 20Q20 41 4 20Z',[[20,20,5]]],
  signals:['M6 26L17 9V23L31 9L24 31'],
  medical:['M15 6H25V15H34V25H25V34H15V25H6V15H15Z'],
  transport_corps:['M5 24V12H22V24ZM22 16H29L35 24H22',[[11,29],[29,29]]],
  garrison:['M8 9L20 5L32 9V20Q31 30 20 35Q9 30 8 20ZM12 18H28M20 11V28'],
  battleship:[hull+'M8 22V16H14V22M18 22V8H22V22M26 22V16H32V22M12 9H28'],
  battlecruiser:[hull+'M10 22L19 9V22M24 22V16H35M6 34H21'],
  carrier:['M4 21H36M8 22L13 29H29L33 22M12 20V12H18V20M24 10H34M29 6V15'],
  heavy_cruiser:[hull+'M12 21V10H17V21M23 21V10H28V21'],
  cruiser:[hull+'M15 21V14H25V21M20 14V6'],
  destroyer:['M5 25L35 19L29 28H9ZM12 22L16 13H20V21M25 20L32 12'],
  frigate:[hull+'M8 8L20 20L32 8'],
  submarine:[track+'M17 13V6H24M7 33Q14 29 20 33T33 33'],
  torpedo_boat:['M5 26H34L26 32H10ZM6 10H24L34 15L24 20H6L11 15Z'],
  minesweeper:['M20 5V26M10 15H30M13 8L27 22M13 22L27 8M5 31Q12 27 20 31T35 31',[[20,15,5]]],
  freighter:[hull+'M8 22V13H32V22M16 13V22M24 13V22'],
  tanker:[hull+'M20 5Q8 19 20 19Q32 19 20 5Z'],
  air_superiority:[plane+'M6 13L20 5L34 13'],
  patrol:['M32 14A13 13 0 1 0 32 26M32 6V14H24M14 24L20 14L26 24'],
  intercept:['M6 10L17 20L6 30M34 10L23 20L34 30M20 6V12M20 28V34'],
  fighter_escort:[plane+'M5 13L10 8L15 13M25 13L30 8L35 13'],
  ground_support:['M9 6L26 23M15 23H26V12M5 32H35M8 27H12M28 27H32'],
  naval_strike:[hull+'M20 5V18M13 12L20 19L27 12'],
  interdiction:['M6 7L34 33M34 7L6 33M14 6H26M14 34H26'],
  recon:['M5 12L20 6L35 12M26 26L34 34M27 21A9 9 0 1 1 9 21A9 9 0 1 1 27 21',[[18,21]]],
  airlift:['M5 17L20 9L35 17M20 6V22M12 22H28V33H12ZM20 22V33'],
  airdrop:[chute+'M14 27H26V35H14Z'],
  rank:['M20 5L24 15L35 16L27 23L29 34L20 28L11 34L13 23L5 16L16 15Z'],
  battalion:['M15 9V31M25 9V31'], regiment:['M10 9V31M20 9V31M30 9V31'],
  brigade:['M10 10L30 30M10 30L30 10'],
  division:['M5 12L17 28M5 28L17 12M23 12L35 28M23 28L35 12'],
  corps:['M5 14L13 26M5 26L13 14M16 14L24 26M16 26L24 14M27 14L35 26M27 26L35 14'],
  army:[chevron+'M7 32L20 20L33 32M12 6H28'],
  fleet:[hull+'M5 10H16L13 16H8ZM24 10H35L32 16H27Z'],
  wing:['M5 10L20 18L35 10M7 18L20 25L33 18M12 27L20 32L28 27'],
  headquarters:['M9 35V6Q17 2 23 8L33 7V23Q25 26 19 21L9 22'],
  supplied:['M6 10H34V31H6ZM12 20L18 26L28 15'],
  low_supply:['M6 10H34V31H6ZM11 16V25M16 16V25'],
  isolated:['M15 6H6V15M25 6H34V15M6 25V34H15M34 25V34H25',[[20,20,6]]],
  depleted:['M6 31V9H17M34 9V31H23M11 20H29'],
  wounded:['M6 24H14L18 9L23 32L27 19H34'],
  fatigue:['M7 10L20 20L33 10M7 20L20 30L33 20'],
  morale:['M20 6V33M10 24L20 34L30 24M7 9H33'],
  entrenched:['M5 12H12V26H28V12H35M6 32H34'],
  moving:['M7 8L19 20L7 32M20 8L32 20L20 32'],
  engaging:[cross+'M5 17L8 10L16 9M24 9L32 10L35 17M8 34H32'],
  retreating:['M20 8L8 20L20 32M8 20H32V32'],
  resting:['M28 8A14 14 0 1 0 32 28Q14 27 28 8Z'],
  waiting:['M10 6H30V11L13 29V34H27V29L10 11Z'],
  broken:['M7 7H21L14 20H25L17 33H33M7 14V33M33 7V26'],
}
export function badge(id) {
  const [path, studs=[]] = marks[id]
  const c = surface(40,40,2)
  const brass = c.createLinearGradient(0,4,6,35)
  ;['#c68d49','#fff7cc','#e5b775','#ab733c','#ffdf99'].forEach((v,i)=>brass.addColorStop(i/4,v))
  for (const [width,color] of [[5.4,'#171511'],[3.8,'#996431'],[2.8,brass]]) {
    paint(c,path,null,color,width)
    for (const [x,y,r=3] of studs) disc(c,x,y,r+(width-2.8)/2,color)
  }
  return c.canvas
}
