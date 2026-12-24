// Independent of the frozen round 30 masters. Coordinates are logical pixels.
// Keep labels keyed to the design, so sorting the production sheet cannot change translations.
import { Path2D } from '@napi-rs/canvas'
import { surface, paint } from './metal.mjs'

export function systemIcon(id) {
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
  const plus = 'M28 22v10M23 27h10', tick = 'M23 27l3 3 7-7'
  function seal(mark, danger = false) {
    stud(28, 27, 8.8, danger ? red : blue)
    line(mark, 2.6)
  }
  function cog(x, y, r) {
    const path = new Path2D()
    for (let i = 0; i < 32; i++) {
      const angle = (i - 0.5) * Math.PI / 16
      const radius = i % 4 < 2 ? r : r * 0.76
      const px = x + Math.cos(angle) * radius, py = y + Math.sin(angle) * radius
      if (!i) path.moveTo(px, py)
      else path.lineTo(px, py)
    }
    path.closePath()
    plate(path)
    stud(x, y, r * 0.39, blue)
  }
  function bust(x, y, r) {
    stud(x, y, r)
    at(x, y + r, () => {
      c.scale(r / 5, r / 5)
      plate('M-10 13V10Q-10 2 0 2T10 10V13Z')
    })
  }
  function coins(x, y, n) {
    for (let i = 0; i < n; i++)
      at(x, y - i * 5, () => plate('M-9 -4H9V0Q0 5 -9 0Z'))
    at(x, y - n * 5 + 1, () => plate('M-9 0C-9-4 9-4 9 0S-9 4 -9 0Z'))
  }
  function seat() {
    plate('M8 24V9Q8 5 12 5H26Q30 5 30 9V24Z', blue)
    line('M8 26V34M30 26V34')
    plate('M4 17H9V23H29V17H34V28H4Z')
  }
  function flask() {
    plate('M12 5H24V8H22V17L32 32Q33 35 29 35H7Q3 35 4 32L14 17V8H12Z', blue)
    plate('M8 32L13 24Q17 21 23 24L28 32Z')
    stud(17, 18, 1.6)
  }
  function factory() {
    plate('M5 34V17L15 11V18L24 12V19H27V5H33L35 34Z')
    cut('M10 25V29M16 25V29M22 25V29M29 9H32', 2.6)
  }
  function scroll() {
    plate('M6 11Q6 5 11 5H33Q29 6 29 11V31H6Z', blue)
    line('M11 12H23M11 18H19', 2)
    plate('M4 28H27Q27 34 31 34H10Q4 34 4 28Z')
  }
  const shield = 'M20 4L34 9V18Q34 29 20 35Q6 29 6 18V9Z'
  const wheel = (x, y) => stud(x, y, 3.4, blue)
  function crate() {
    plate('M5 14H27V34H5Z')
    cut('M9 17H23V31H9ZM9 31L23 17', 2)
  }
  const icons = {
    // Political authority
    politics: ['Politics', () => {
      line('M20 4V9M20 5H26', 2.3)
      plate('M9 19A11 11 0 0 1 31 19Z')
      cut('M17 17L19 10M23 17L21 10', 1.4)
      plate('M5 21H35V34H5Z', blue)
      line('M10 24V31M16 24V31M24 24V31M30 24V31M4 34H36', 2.6)
    }],
    cabinet: ['Appoint minister', () => {
      bust(19, 11, 6)
      plate('M4 25H34L31 35H7Z', blue)
      line('M15 30H23', 2)
      line('M30 7V17M25 12H35', 3)
    }],
    law: ['Enact law', () => {
      line('M17 16L34 30', 4.2)
      plate('M5 20L18 4 26 10 13 26Z')
      cut('M9 16L16 22M15 9L22 15')
      plate('M4 35V31H22V35Z')
    }],
    authorize: ['Grant power', () => {
      ring(12, 13, 7, 3.8)
      line('M17 18L31 32M23 24L28 19M28 29L33 24', 3.5)
      line('M30 5V15M25 10H35', 3)
    }],
    reform: ['Reform', () => {
      plate('M4 35V29H14V23H24V17H35V35Z', blue)
      line('M6 22L21 7M12 7H21V16', 3.7)
    }],
    coalition: ['Form coalition', () => {
      bust(20, 8, 4)
      bust(10, 20, 4)
      bust(30, 20, 4)
      line('M6 14Q8 8 12 7M28 7Q33 8 34 14M17 34H23', 2)
    }],
    agenda: ['Answer motion', () => {
      plate('M5 6H35V28H18L9 35V28H5Z', blue)
      line('M16 12L10 18 16 23M11 18H23Q29 18 29 24', 3.2)
    }],
    mandate: ['Revoke power', () => {
      ring(12, 13, 7, 3.8)
      line('M17 18L31 32M23 24L28 19M28 29L33 24', 3.5)
      line('M6 34L34 6', 4, red)
    }],
    // Economy
    economy: ['Economy', () => {
      coins(25, 30, 4)
      stud(14, 25, 10)
      cut(circle(14, 25, 6.7))
      cut('M12 23H16V27H12Z', 1.3)
    }],
    budget: ['Allocate budget', () => {
      stud(20, 10, 6)
      line('M20 16V21M10 25V21H30V25')
      for (const x of [11, 29]) at(x, 32, () => {
        c.scale(0.82, 1)
        coins(0, 0, 1)
      })
    }],
    cut_spending: ['Cut spending', () => {
      coins(14, 31, 2)
      line('M6 7L34 24M6 17L34 6', 2.6)
      ring(30, 8, 4)
      ring(30, 23, 4)
    }],
    census: ['Census', () => {
      bust(12, 12, 4.6)
      line('M5 33H35M23 26V20M29 26V13M35 26V6', 3)
    }],
    labor: ['Assign labour', () => {
      plate('M6 21Q6 8 17 8H23Q34 9 34 21Z')
      cut('M16 10L17 18M24 10L23 18')
      line('M5 22H35M6 31H34M10 27L6 31 10 35M30 27L34 31 30 35', 2.5)
    }],
    ration: ['Set rations', () => {
      plate('M4 20H33Q31 31 24 32H12Q6 30 4 20Z')
      cut('M7 24H30')
      line('M19 19L30 9', 3)
      plate('M23 13Q26 3 33 5Q39 12 23 13Z')
      line('M11 7V16M6 11H16', 2.8)
    }],
    trade: ['Start trade', () => {
      line('M5 11H30L24 5M35 29H10L16 35', 3.4)
      stud(11, 21, 5.5)
      plate('M24 16H35V24H24Z', blue)
    }],
    ledger: ['Ledger', () => {
      plate('M7 5H33V35H7Z', blue)
      line('M13 6V34M17 13H28M18 21H28M18 27H28', 2.2)
      line('M5 12H9M5 20H9M5 28H9')
    }],
    // Combined arms
    military: ['Military', () => {
      plate('M5 23Q5 6 20 6T35 23L31 26 20 23 9 26Z')
      cut('M9 21Q20 17 31 21M19 10L18 16')
      line('M10 27Q20 42 30 27', 2.8)
    }],
    recruit: ['Raise unit', () => {
      bust(15, 16, 5.8)
      plate('M6 15Q6 5 15 5T24 15Z', blue)
      seal(plus)
    }],
    train: ['Train troops', () => {
      ring(20, 20, 14, 2.8)
      ring(20, 20, 8, 2.5)
      stud(20, 20, 3.4, red)
      line('M21 19L34 6M29 5V11H35', 2.1)
    }],
    march: ['March', () => {
      plate('M6 8H20V22L31 26Q35 27 35 32H6Z')
      cut('M7 28H31M15 13H19M15 18H19')
      line('M26 6L33 12 26 18', 3)
    }],
    attack: ['Attack', () => {
      plate('M4 30L22 12 15 10 35 4 30 25 27 18 10 35Z', red)
      line('M5 20L15 10M20 34L30 24', 2.4)
    }],
    defend: ['Defend', () => {
      plate(shield, blue)
      plate('M11 23V14H15V17H18V14H22V17H25V14H29V23Z')
      cut('M20 21V23', 2.4)
    }],
    retreat: ['Retreat', () => {
      line('M34 33V24Q34 15 25 15H8', 4)
      plate('M18 5L4 15 18 25Z')
      line('M6 30H21M6 35H15', 2.1)
    }],
    land: ['Land troops', () => {
      plate('M4 20L20 15 36 20 30 29H10Z', blue)
      line('M20 24V5M13 12L20 5 27 12', 3.2)
      line('M5 33Q9 29 13 33T21 33T29 33T35 33', 2.6)
    }],
    // Industry
    industry: ['Industry', factory],
    build: ['Build', () => {
      line('M9 34V6M5 13H35M9 6H18L34 13M10 23L17 13M26 13V23', 2.6)
      plate('M18 23H34V32H18Z')
      cut('M22 24V31M30 24V31')
    }],
    repair: ['Repair', () => {
      plate('M5 29L21 15Q18 4 29 4L25 11 29 15 36 10Q36 21 25 20L11 35Q4 36 5 29Z')
      cut(circle(10, 30, 1.6))
    }],
    relocate: ['Move facility', () => {
      plate('M4 33V19L13 13V19L22 13V21H26V11H31V33Z', blue)
      line('M10 27H35M29 21L35 27 29 33', 3.5)
    }],
    convert: ['Retool line', () => {
      plate('M5 5H15V15H5Z', blue)
      stud(30, 29, 5.5)
      line('M20 10H30V18M25 14L30 19 35 14M20 29H10V21M5 25L10 20 15 25', 2.6)
    }],
    maintain: ['Maintenance', () => {
      plate('M4 19L16 12 24 16 32 10 35 12 25 24V32H7Z', blue)
      line('M10 14V8H19M15 9V14M6 19H11L7 26', 2.2)
      plate('M32 21Q23 33 32 34Q40 33 32 21Z')
    }],
    procure: ['Buy equipment', () => {
      line('M4 9H8L13 27H32L35 16', 3)
      cog(21, 13, 9.5)
      wheel(15, 32)
      wheel(29, 32)
    }],
    mobilize: ['Mobilise plants', () => {
      factory()
      line('M6 12L14 5 22 12M6 20L14 13 22 20', 3)
    }],
    // Technology
    science: ['Science', flask],
    research: ['Start research', () => {
      plate('M10 5H24V9H21V29Q16 39 12 29V9H10Z', blue)
      plate('M14 18H19V29Q16 33 14 29Z')
      seal('M26 23L32 27 26 31Z')
    }],
    queue: ['Queue project', () => {
      line('M6 8H9M15 8H32M6 17H9M15 17H23M6 26H9M15 26H17', 3.5)
      seal(plus)
    }],
    suspend: ['Pause research', () => {
      flask()
      seal('M25 23V31M31 23V31')
    }],
    pilot: ['Start pilot', () => {
      plate('M14 25C14 21 8 20 8 14A12 11 0 0 1 32 14C32 20 26 21 26 25Z', blue)
      line('M17 24V17L13 13M23 24V17L27 13M15 29H25M17 34H23', 2.8)
    }],
    apply: ['Roll out', () => {
      line('M20 24V6M14 12L20 6 26 12M15 25L5 15M5 22V15H12M25 25L35 15M28 15H35V22', 2.7)
      plate('M9 29H31V35H9Z')
    }],
    co_research: ['Joint research', () => {
      for (const x of [11, 29]) at(x, 0, () => {
        plate('M-6 6H6V10H4V29Q0 37 -4 29V10H-6Z', blue)
        line('M0 22V29', 3.2)
      })
      line('M11 17H29', 2.5)
    }],
    license: ['Request licence', () => {
      scroll()
      plate('M22 24L19 36 26 32 32 36 30 24Z', red)
      stud(26, 22, 6.5)
      cut(circle(26, 22, 3))
    }],
    // Diplomacy
    diplomacy: ['Diplomacy', () => {
      plate('M7 14L14 10 21 12 34 22 24 31 18 29 7 21Z')
      cut('M21 25L25 29M25 22L29 26M17 27L20 30')
      plate('M31 14L23 9 13 16Q14 22 22 16L31 23Z')
      plate('M4 19L9 8 14 10 8 23Z M26 10L31 8 36 20 31 23Z', blue)
    }],
    propose: ['Offer treaty', () => {
      scroll()
      seal('M23 27H33M29 23L33 27 29 31')
    }],
    counter: ['Counteroffer', () => {
      scroll()
      line('M34 32Q34 19 16 22M22 16L15 22 22 28', 3.5)
    }],
    sign: ['Sign treaty', () => {
      line('M5 34H34M6 29Q6 17 10 25T16 27', 2.3)
      plate('M17 27Q16 8 35 4Q33 20 17 27Z')
      cut('M18 25L30 10M25 16L24 12M23 19H27')
    }],
    guarantee: ['Guarantee', () => {
      plate(shield, blue)
      ring(16, 19, 6, 2.8)
      ring(24, 19, 6, 2.8)
    }],
    declare_war: ['Declare war', () => {
      plate('M6 7L15 4 19 9 31 5 27 14 33 20 21 23 15 18 6 23Z', red)
      line('M6 5V34', 3.4)
      plate('M12 32L31 13 36 12 35 17 16 36Z')
      line('M14 24L24 34')
    }],
    peace: ['Seek peace', () => {
      line('M7 34Q20 27 30 8', 2.8)
      plate('M26 15Q25 6 35 4Q35 13 26 15Z M20 21Q10 15 16 6Q23 11 20 21Z M13 28Q3 25 5 15Q14 18 13 28Z M23 23Q26 15 36 18Q31 26 23 23Z M14 30Q22 26 29 32Q21 37 14 30Z')
    }],
    join: ['Join alliance', () => {
      for (const x of [6, 18]) at(x, 0, () => {
        line('M0 7V33', 2.6)
        plate('M0 6L15 12 0 18Z')
      })
      seal(plus)
    }],
    // Logistics
    logistics: ['Logistics', () => {
      plate('M5 9H24V27H5Z')
      cut('M9 13H20V23H9ZM9 13L20 23')
      plate('M24 15H31L36 22V27H24Z', blue)
      line('M5 28H35')
      wheel(12, 30)
      wheel(29, 30)
    }],
    dispatch: ['Dispatch', () => {
      crate()
      line('M14 9H35M30 4L35 9 30 14', 3)
      line('M30 21H35M30 27H33', 2)
    }],
    reroute: ['Reroute', () => {
      line('M7 27V14Q7 6 15 6H22Q30 6 30 14V30M24 24L30 31 36 24', 3)
      stud(7, 30, 4, blue)
      line('M16 17L24 25M24 17L16 25', 3, red)
    }],
    priority: ['Set priority', () => {
      line('M6 16L15 7 24 16M6 27L15 18 24 27M15 21V34', 3.4)
      line('M30 11H35M30 20H35M30 29H35', 2.6)
    }],
    reserve: ['Set reserves', () => {
      plate('M5 5H33V34H5Z', blue)
      line('M8 10H30M9 29H29M29 17V23', 2)
      ring(17, 20, 6, 2.5)
      line('M17 20L13 16M17 20L22 18M17 20L16 25', 2)
    }],
    replenish: ['Resupply', () => {
      crate()
      line('M11 13V9H21V13')
      seal(plus)
    }],
    escort: ['Escort', () => {
      plate('M4 23L17 18 32 23 26 32H10Z')
      line('M17 19V8M10 17V13H22', 2.6)
      plate('M20 8L28 5 36 8V15Q36 22 28 26Q20 22 20 15Z', blue)
      line('M28 10V20', 2.6)
      line('M6 35H30', 2)
    }],
    embargo: ['Block transit', () => {
      line('M9 33V19M31 33V19M5 34H13M27 34H35', 3)
      plate('M4 9H36V21H4Z', red)
      line('M7 19L13 11M17 19L23 11M27 19L33 11', 3)
    }],
    // Room and seat controls
    host: ['Create room', () => {
      plate('M4 13L18 5 32 13V33H4Z', blue)
      line('M10 17H25M10 23H16M10 28H14', 2.5)
      seal(plus)
    }],
    browse_room: ['Find room', () => {
      for (const y of [6, 15, 24]) at(0, y, () => {
        plate('M4 0H28V6H4Z', blue)
        line('M8 3H11', 2)
      })
      ring(25, 23, 7.4, 3.1)
      line('M30 29L36 35', 3.2)
    }],
    enter_room: ['Join room', () => {
      plate('M16 5H33V34H16Z', blue)
      line('M5 20H26M19 13L26 20 19 27', 3.8)
    }],
    leave_room: ['Leave room', () => {
      plate('M16 5H33V34H16Z', blue)
      line('M26 20H5M12 13L5 20 12 27', 3.8)
    }],
    invite: ['Invite player', () => {
      plate('M5 13H35V33H5Z', blue)
      bust(20, 10, 5)
      plate('M5 15L20 25 35 15V33H5Z')
      cut('M7 31L15 24M33 31L25 24')
    }],
    claim_seat: ['Claim seat', () => {
      seat()
      line('M14 14L18 18 25 10', 2.8)
    }],
    swap_seat: ['Swap seats', () => {
      bust(10, 12, 3.8)
      bust(30, 17, 3.8)
      line('M16 8H31L27 4M24 32H9L13 36', 2.7)
    }],
    spectate: ['Spectate', () => {
      plate('M4 25L11 7H17L19 24Z M21 24L23 7H29L36 25Z')
      line('M16 16H24M17 22H23', 3.3)
      stud(11.5, 25.5, 7.6, blue)
      stud(28.5, 25.5, 7.6, blue)
      line('M8 25L10 22M25 25L27 22', 1.7)
    }],
    ready: ['Ready', () => {
      ring(20, 20, 15, 2.6)
      line('M11 20L17 26 29 13', 4)
    }],
    cancel_ready: ['Not ready', () => {
      ring(20, 20, 15, 2.6)
      line('M11 20H29', 4.5, red)
    }],
    kick: ['Remove player', () => {
      bust(14, 13, 6)
      line('M22 23H35M29 17L35 23 29 29', 3.4, red)
    }],
    permissions: ['Seat rights', () => {
      plate('M6 6H28V34H6Z', blue)
      bust(17, 14, 3.7)
      ring(22, 25, 5, 2.8)
      line('M27 25H35M30 25V30M35 25V28', 3)
    }],
    delegate: ['Delegate to AI', () => {
      line('M20 7V12M5 19V26M35 19V26', 3.2)
      stud(20, 6, 2.8)
      plate('M8 12H32V32H8Z', blue)
      stud(15, 20, 2.6)
      stud(25, 20, 2.6)
      line('M16 27H24', 2.1)
    }],
    takeover: ['Take control', () => {
      plate('M12 24V11Q14 6 17 11V6Q20 2 22 6V10Q25 5 27 10V14Q30 10 32 14V25L27 35H15L5 21Q5 16 9 19Z')
      cut('M17 11V20M22 10V19M27 14V20M13 25Q18 25 20 30')
    }],
    disconnect: ['Disconnected', () => {
      line('M5 12Q20 0 35 12M10 19Q20 11 30 19M15 26Q20 21 25 26', 2.8)
      stud(20, 32, 2.7)
      line('M5 5L34 34', 3.6, red)
    }],
    reconnect: ['Reconnect', () => {
      line('M6 21Q6 5 20 5T34 19M28 14L34 20 36 12', 2.9)
      line('M11 23Q20 15 29 23M15 28Q20 24 25 28', 2.4)
      stud(20, 34, 2.6)
    }],
    sync: ['Sync progress', () => {
      line('M5 17Q9 4 20 6Q29 6 33 14M33 6V15H24M35 23Q31 36 20 34Q11 34 7 26M7 34V25H16', 2.7)
      line('M13 20H27', 2.4)
      stud(20, 20, 3.2, blue)
    }],
    resend: ['Resend order', () => {
      plate('M4 15L35 5 27 32 18 23Z')
      cut('M17 22L31 9')
      line('M6 31Q12 37 18 30V26M12 30L18 25 22 31', 2.4)
    }],
    verify: ['Verify content', () => {
      plate('M5 8H26V26H5Z', blue)
      cut('M10 11H22')
      line('M9 13H21M9 18H15', 2.2)
      ring(24, 23, 9)
      line('M31 30L36 35', 3.3)
      line('M19 23L23 26 29 20', 2.5)
    }],
    launch: ['Launch room', () => {
      plate('M5 13L20 5 35 13V33H5Z', blue)
      plate('M16 13L28 21 16 29Z')
    }],
    // Preferences and accessibility
    settings: ['Settings', () => cog(20, 20, 16)],
    language: ['Language', () => {
      ring(18, 18, 13.5)
      line('M5 18H31M18 5Q7 18 18 31M18 5Q29 18 18 31', 2.1)
      plate('M19 21H36V32H30L26 36V32H19Z', blue)
      line('M23 26H32', 2.3)
    }],
    sound: ['Volume', () => {
      speaker()
      line('M25 14Q31 20 25 26M30 8Q41 20 30 32', 2.7)
    }],
    mute: ['Mute', () => {
      speaker()
      line('M25 14L35 26M25 26L35 14', 3.2, red)
    }],
    display: ['Display', () => {
      plate('M4 6H36V28H4Z', blue)
      line('M20 29V34M12 34H28M9 15L13 11M10 22L21 11', 2.5)
    }],
    fullscreen: ['Full screen', () => {
      plate('M4 8H36V32H4Z', blue)
      line('M19 21L11 26V20M11 26H17M21 19L29 14V20M29 14H23', 2.2)
    }],
    keybind: ['Key bindings', () => {
      plate('M4 9H36V31H4Z', blue)
      for (const x of [9, 16, 23, 30])
        for (const y of [14, 20]) at(x, y, () => line('M0 0H1', 2.6))
      line('M13 26H27', 2.5)
    }],
    text_size: ['Text size', () => {
      line('M10 7H28M10 14V7M28 14V7M19 9V26M14 26H24', 3.3)
      line('M5 33H35M9 29L5 33 9 36M31 29L35 33 31 36', 2.3)
    }],
    contrast: ['High contrast', () => {
      stud(20, 20, 15, blue)
      plate('M20 5A15 15 0 0 0 20 35Z')
    }],
    color_blind: ['Colour aid', () => {
      stud(20, 14, 9)
      plate('M4 33L13 17 22 33Z', blue)
      plate('M22 19H35V33H22Z', red)
      line('M25 28L31 22M30 30L33 27', 1.8)
    }],
    reduce_motion: ['Less motion', () => {
      line('M6 10H17M4 20H13M6 30H17', 2.8)
      ring(25, 20, 10, 3)
      line('M11 5L35 34', 3.1, red)
    }],
    defaults: ['Reset defaults', () => {
      line('M6 18Q6 6 20 5Q34 6 34 20T20 34Q10 34 7 27M4 10L6 18 14 14', 2.8)
      cog(20, 20, 8)
    }],
  }
  function speaker() {
    plate('M4 14H10L20 6V34L10 26H4Z')
    cut('M10 15V25')
  }
  const [english, draw] = icons[id]
  draw()
  const out = surface(80, 80)
  out.drawImage(c.canvas, 0, 0, 80, 80)
  return { english, bitmap: out.canvas }
}
