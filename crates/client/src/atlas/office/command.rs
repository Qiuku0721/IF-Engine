//! All targets and unit identities come from the current scenario and seat.
use super::*;
use game_content::joint::Class;
use game_session::map_view::{
    ArmyOrder, Force, JointOrder, JointView, MapView, Mission, Posture, Stage,
};

pub(super) const TABS: [&str; 7] = [
    "陆军调度",
    "海军行动",
    "空军行动",
    "联合指挥",
    "战况战果",
    "后勤运输",
    "编制装备",
];

pub(super) fn records(h: &MapHost, v: &MapView, tab: usize) -> Vec<Row> {
    let mut rows = vec![];
    let j = h.joint().expect("valid strategy seat");
    match tab {
        0 => land(h, v, &mut rows),
        1..=3 => {
            if let Some(j) = &j {
                operations(h, v, j, tab, &mut rows)
            }
        }
        4 => results(h, v, j.as_ref(), &mut rows),
        5 => supply(h, v, &mut rows),
        _ => equipment(h, v, j.as_ref(), &mut rows),
    }
    if rows.is_empty() {
        rows.push(Row::new(TABS[tab], "当前剧本与席位暂无可见记录"))
    }
    if v.tick >= v.end {
        for r in &mut rows {
            r.buttons.clear()
        }
    }
    rows
}

fn land(h: &MapHost, v: &MapView, rows: &mut Vec<Row>) {
    let Some(a) = &v.army else { return };
    for u in &a.units {
        let force = Force::Unit(u.id);
        let mut r = Row::new(
            &u.name,
            format!(
                "{}  {}  兵力 {}/{}  装备 {}/{}  组织 {:.1}%  疲劳 {:.1}%  {}",
                h.region_key(u.position),
                h.templates().unwrap()[&u.template].name,
                u.personnel,
                u.establishment,
                u.equipment,
                u.required_equipment,
                u.organization_bp as f32 / 100.,
                u.fatigue_bp as f32 / 100.,
                match u.posture {
                    Posture::Ready => "待命",
                    Posture::Garrison => "驻防",
                    Posture::Reserve => "预备",
                }
            ),
        );
        if u.embarked || u.personnel == 0 {
            r.text.push_str(if u.embarked {
                "  已登船"
            } else {
                "  无兵员"
            });
            rows.push(r);
            continue;
        }
        let b = a.battle.as_ref();
        let report = b.and_then(|b| b.units.iter().find(|x| x.id == u.id));
        if let Some(x) = report.filter(|x| x.contact.is_some() || x.movement.is_some()) {
            if let Some(m) = &x.movement {
                r.text.push_str(&format!(
                    "  前往 {}  进度 {}/{}",
                    h.region_key(m.to),
                    m.progress,
                    m.distance
                ))
            }
            if x.movement.as_ref().is_some_and(|m| m.retreat) {
                r.text.insert_str(0, "撤退中  ");
            } else {
                r = r.action("撤退", Order::Army(ArmyOrder::Withdraw(u.id)));
            }
            rows.push(r);
            continue;
        }
        if u.march.is_some() || u.reform_until.is_some() {
            if let Some(m) = &u.march {
                for l in &m.legs {
                    r.text.push_str(&format!(
                        "  → {} 第 {} 时抵达",
                        h.region_key(l.to),
                        l.arrive
                    ))
                }
            }
            if let Some(end) = u.reform_until {
                r.text.push_str(&format!("  第 {end} 时完成改编"))
            }
            rows.push(r.action("停止", Order::Army(ArmyOrder::Stop(u.id))));
            continue;
        }
        for (label, posture) in [
            ("待命", Posture::Ready),
            ("驻防", Posture::Garrison),
            ("预备", Posture::Reserve),
        ] {
            if posture != u.posture {
                r = r.action(
                    label,
                    Order::Army(ArmyOrder::Post {
                        force: force.clone(),
                        posture,
                    }),
                )
            }
        }
        rows.push(r);
        if let Some(b) = b.filter(|b| b.active) {
            for f in b.front.iter().filter(|f| f.own == u.position) {
                rows.push(
                    Row::new(
                        &u.name,
                        format!("前线  {} → {}", h.region_key(f.own), h.region_key(f.enemy)),
                    )
                    .action(
                        "进攻",
                        Order::Army(ArmyOrder::Attack {
                            force: force.clone(),
                            to: f.enemy,
                        }),
                    ),
                )
            }
        }
        for k in v.regions.keys() {
            let Some(to) = h.region(k).filter(|&to| to != u.position) else {
                continue;
            };
            if let Ok(m) = h.preview(force.clone(), to) {
                let route = m
                    .legs
                    .iter()
                    .map(|l| format!("{} ({} km · 第 {} 时)", h.region_key(l.to), l.km, l.arrive))
                    .collect::<Vec<_>>()
                    .join(" → ");
                let march = |garrison| {
                    Order::Army(ArmyOrder::March {
                        force: force.clone(),
                        to,
                        garrison,
                    })
                };
                let mut row =
                    Row::new(&u.name, format!("至 {k}  途经 {route}")).action("行军", march(false));
                if v.regions[k].controller == v.seat {
                    row = row.action("进驻", march(true));
                }
                rows.push(row.action("定位", Order::Locate(k.clone())));
            }
        }
    }
}

fn task(m: &Mission) -> (&'static str, &str) {
    use Mission::*;
    match m {
        Control(k) => ("制海", k),
        Search(k) => ("搜索", k),
        Intercept(k) => ("截击", k),
        Blockade(k) => ("封锁", k),
        Transport(k) => ("运输", k),
        Escort(k) => ("护航", k),
        Recon(k) => ("侦察", k),
        Superiority(k) => ("制空", k),
        Strike(k) => ("轰炸", k),
        Support(k) => ("支援", k),
        Landing { target, .. } => ("登陆", target),
    }
}
pub(super) fn reason(d: Decision) -> &'static str {
    match d {
        Decision::InvalidRatio => "分配比例超出范围",
        Decision::Unauthorized => "无权限或目标不符合交战条件",
        Decision::Busy => "编队忙碌或需要维修",
        Decision::Capacity => "运力、基地容量或库存不足",
        Decision::MissingSupport => "缺少运输、护航或空中支援",
        Decision::NoRoute => "路线不可达或航程不足",
        Decision::NotTogether => "编队未集结",
        Decision::TooLate => "剩余时间不足",
        Decision::Conflict => "命令冲突",
        Decision::StaleGovernment => "政府已变更",
        Decision::UnknownRegion => "目标区域未知",
        _ => "请核对编制、驻地和任务条件",
    }
}

fn sortie(h: &MapHost, rows: &mut Vec<Row>, units: Vec<String>, mission: Mission) {
    let (label, target) = task(&mission);
    let title = format!("{label}  {target}");
    let hours = if matches!(mission, Mission::Landing { .. }) {
        12
    } else {
        4
    };
    let team = if let Mission::Landing { unit, .. } = &mission {
        format!("{unit} + {}", units.join(" + "))
    } else {
        units.join(" + ")
    };
    let order = JointOrder::Launch {
        units,
        mission,
        hours,
        intensity_bp: 10000,
        reserve: 0,
    };
    let row = match h.preview_joint(&order) {
        Ok(p) => Row::new(
            title,
            format!(
                "{} → {}  驻留 {hours} 时  燃料 {}  出动 {}  留守 {}  {team}",
                p.origin,
                p.route.join(" → "),
                p.fuel,
                p.group.iter().map(|e| u64::from(e.launched)).sum::<u64>(),
                p.group.iter().map(|e| u64::from(e.held_back)).sum::<u64>()
            ),
        )
        .action(label, Order::Joint(order)),
        Err(d) => Row::new(title, format!("{}  {team}", reason(d))),
    };
    rows.push(row)
}

fn operations(h: &MapHost, v: &MapView, j: &JointView, tab: usize, rows: &mut Vec<Row>) {
    use Mission::*;
    let book = h.definitions().joint().unwrap();
    if tab == 3 {
        for m in &j.missions {
            let (label, k) = task(&m.mission);
            let row = Row::new(
                format!("行动 {}  {label}", m.id),
                format!(
                    "{k}  {}  任务剩余 {} 时  燃料 {}  每时消耗 {}  {} → {}  编队 {}",
                    match m.stage {
                        Stage::Preparing => "准备",
                        Stage::Outbound => "出发",
                        Stage::Station => "执勤",
                        Stage::Returning => "返航",
                        Stage::Stranded => "受困",
                    },
                    m.remaining,
                    m.fuel,
                    m.burn,
                    m.origin,
                    m.route.join(" → "),
                    m.group
                        .iter()
                        .map(|e| format!("{} × {}", e.key, e.launched))
                        .collect::<Vec<_>>()
                        .join(" + ")
                ),
            );
            rows.push(
                if matches!(m.stage, Stage::Returning | Stage::Stranded) || m.remaining == 0 {
                    row
                } else {
                    row.action("召回", Order::Joint(JointOrder::Recall(m.id)))
                },
            )
        }
        if j.missions.is_empty() {
            rows.push(Row::new("行动队列", "暂无行动，前往海军或空军页派遣编队"))
        }
        if let Some(a) = &v.army {
            for u in a.units.iter().filter(|u| !u.embarked && u.personnel > 0) {
                let base = h.region_key(u.position);
                let units: Vec<_> = j
                    .groups
                    .iter()
                    .filter(|(id, g)| {
                        !j.missions
                            .iter()
                            .any(|m| m.group.iter().any(|e| e.key == **id))
                            && g.base == base
                            && g.count > 0
                            && (g.damage == 0 || book.platforms[&g.model].class.air())
                            && g.refit.is_none()
                            && matches!(
                                book.platforms[&g.model].class,
                                Class::Transport
                                    | Class::Destroyer
                                    | Class::Cruiser
                                    | Class::Support
                                    | Class::Fighter
                            )
                    })
                    .map(|(k, _)| k.clone())
                    .collect();
                if units.is_empty() {
                    continue;
                }
                for k in book
                    .beaches
                    .keys()
                    .chain(book.bases.keys())
                    .filter(|k| **k != base)
                {
                    sortie(
                        h,
                        rows,
                        units.clone(),
                        Landing {
                            unit: u.key.clone(),
                            target: k.clone(),
                        },
                    )
                }
            }
        }
        return;
    }
    for (id, g) in &j.groups {
        let p = &book.platforms[&g.model];
        if p.class.air() != (tab == 2) {
            continue;
        }
        rows.push(Row::new(
            id,
            format!(
                "基地 {}  型号 {}  数量 {}  损伤 {}  航程 {} 时  每时油耗 {}",
                g.base, g.model, g.count, g.damage, p.range, p.fuel
            ),
        ));
        if let Some(m) = j
            .missions
            .iter()
            .find(|m| m.group.iter().any(|e| e.key == *id))
        {
            rows.push(Row::new(
                "任务执行中",
                format!(
                    "行动 {}  {}  前往联合指挥页查看或召回",
                    m.id,
                    task(&m.mission).0
                ),
            ));
            continue;
        }
        let mut add = |m| sortie(h, rows, vec![id.clone()], m);
        for (sea, s) in &book.sectors {
            match p.class {
                Class::Fighter => {
                    add(Superiority(s.airspace.clone()));
                    add(Recon(s.airspace.clone()))
                }
                Class::Recon => add(Recon(s.airspace.clone())),
                Class::Bomber | Class::Support | Class::Transport => {}
                _ => {
                    add(Control(sea.clone()));
                    add(Search(sea.clone()));
                    add(Intercept(sea.clone()));
                    add(Blockade(sea.clone()))
                }
            }
        }
        for k in book.shipping.keys() {
            match p.class {
                Class::Transport => add(Transport(k.clone())),
                Class::Destroyer | Class::Cruiser | Class::Capital => add(Escort(k.clone())),
                _ => {}
            }
        }
        if matches!(p.class, Class::Bomber | Class::Support) {
            for k in book.beaches.keys().chain(book.bases.keys()) {
                add(Strike(k.clone()));
                if p.class == Class::Support {
                    add(Support(k.clone()))
                }
            }
        }
    }
}

fn results(h: &MapHost, v: &MapView, j: Option<&JointView>, rows: &mut Vec<Row>) {
    if let Some(j) = j {
        for r in j.reports.iter().rev() {
            rows.push(Row::new(
                format!(
                    "第 {} 时  {}",
                    r.tick,
                    match r.event.as_str() {
                        "authorized" => "获准出动",
                        "returned" => "返航入港",
                        "cancelled" => "取消行动",
                        "landed" => "登陆成功",
                        "hit" => "受击",
                        "loss" => "战损",
                        "cargo_lost" => "货损",
                        "facility_damage" => "设施受损",
                        "mission_lost" => "行动损失",
                        "repair" => "修理",
                        "sortie" => "出击",
                        other => other,
                    }
                ),
                format!(
                    "{}  {} {}",
                    r.subject,
                    match r.event.as_str() {
                        "authorized" | "returned" | "cancelled" | "mission_lost" => "行动编号",
                        "landed" => "部队编号",
                        _ => "数量",
                    },
                    r.amount
                ),
            ))
        }
        for t in &j.tracks {
            rows.push(Row::new(
                "侦察接触",
                format!(
                    "{}  {}  第 {} 时发现，第 {} 时失效",
                    t.target, t.zone, t.seen, t.expires
                ),
            ))
        }
    }
    if let Some(a) = &v.army
        && let Some(b) = &a.battle
    {
        rows.push(Row::new(
            if b.active { "交战中" } else { "未交战" },
            format!(
                "前线 {} 段  控制权变更 {} 次",
                b.front.len(),
                b.occupations.len()
            ),
        ));
        for o in b.occupations.iter().rev() {
            rows.push(Row::new(
                h.region_key(o.region),
                format!(
                    "第 {} 时  控制政府 {} → {}",
                    o.tick, o.previous.slot, o.controller.slot
                ),
            ))
        }
        for x in &b.units {
            let Some(u) = a.units.iter().find(|u| u.id == x.id) else {
                continue;
            };
            let l = &x.losses;
            let contact = x.contact.as_ref().map_or("未接敌".to_owned(), |e| {
                format!(
                    "{}  投入 {}  受击 {}  被困 {} 时",
                    if e.defending { "防御" } else { "进攻" },
                    e.committed,
                    x.hit,
                    x.trapped
                )
            });
            rows.push(Row::new(
                &u.name,
                format!(
                    "{}  {contact}  阵亡 {}  伤病 {}  归队 {}  被俘 {}  待修 {}  损毁 {}  被缴 {}",
                    h.region_key(u.position),
                    l.dead,
                    l.wounded,
                    l.recovered,
                    l.prisoners,
                    l.repair,
                    l.destroyed,
                    l.seized
                ),
            ))
        }
    }
    if let Some(j) = j {
        for (id, g) in &j.groups {
            rows.push(Row::new(
                id,
                format!(
                    "{}  存量 {}  损失 {}  损伤 {}  扣留 {}  阵亡 {}  负伤 {}",
                    g.model, g.count, g.lost, g.damage, g.detained, g.dead, g.wounded
                ),
            ))
        }
    }
}
fn stores([a, b, c]: [u64; 3]) -> String {
    format!("口粮 {a}  消耗品 {b}  燃料 {c}")
}
fn supply(h: &MapHost, v: &MapView, rows: &mut Vec<Row>) {
    relief::supply(h, v, rows);
    if let Some(a) = &v.army
        && let Some(b) = &a.battle
    {
        rows.push(Row::new("在途军需", stores(b.inbound)));
        for (k, s) in &b.depots {
            rows.push(Row::new(
                format!("补给站  {}", h.region_key(*k)),
                stores(*s),
            ))
        }
        for x in &b.units {
            let Some(u) = a.units.iter().find(|u| u.id == x.id) else {
                continue;
            };
            let [f, m, o] = x.satisfaction.map(|n| n as f32 / 100.);
            rows.push(Row::new(&u.name,format!("口粮 {} ({f:.1}%)  消耗品 {} ({m:.1}%)  燃料 {} ({o:.1}%)  累计消耗 {}  中断 {}",x.stores[0],x.stores[1],x.stores[2],stores(x.used),stores(x.interrupted))))
        }
    }
    let c = h.definitions();
    if let Some(f) = &c.extensions().freight {
        for e in &f.edges {
            let zone = c
                .joint()
                .and_then(|b| b.shipping.get(&e.id))
                .map_or("", String::as_str);
            rows.push(Row::new(
                &e.id,
                format!(
                    "{} → {}  {}  {} 时  额定容量 {}  船队 {}  单载消耗 {} × {}",
                    e.from, e.to, zone, e.hours, e.capacity, e.fleet, f.fuel, e.fuel_per_load
                ),
            ))
        }
    }
    for (from, to, n) in &v.routes {
        rows.push(Row::new("运输线", format!("{from} → {to}  容量 {n}")))
    }
    for o in h.domestic().unwrap().orders {
        let mut text = format!(
            "{}  需求 {}  发出 {}  签收 {}  损失 {}  被扣 {}  退回 {}  {}",
            o.resource,
            o.requested,
            o.sent,
            o.accepted,
            o.lost,
            o.seized,
            o.returned,
            match o.reason.as_deref() {
                _ if o.cancelled => "已取消，检查返程",
                _ if o.frozen => "已冻结，检查条约",
                _ if o.complete => "已结清",
                Some("embargo") => "禁运，检查外交条约",
                Some("control") => "控制权阻断，定位仓库",
                Some("stock") => "货源短缺，检查发货仓产量",
                Some("escrow") => "托管金不足，检查收货方预算",
                Some("route") => "无可用路线，检查通行与封锁",
                Some("capacity or fuel") => "运力或燃料不足，检查船队及港口",
                Some("sea lift or blockade") => "海运受限，检查护航与封锁",
                Some("deadline") => "预计到达晚于期限",
                Some(other) => other,
                None if o.overdue => "已经逾期",
                None => "",
            }
        );
        for b in o.batches {
            text.push_str(&format!(
                "  {} × {}  预计抵达 {}",
                b.location,
                b.quantity,
                b.eta
                    .map_or_else(|| "待定".to_owned(), |t| format!("第 {t} 时"))
            ))
        }
        let mut row = Row::new(&o.id, text);
        if let Some(contract) = c.scenario().contracts.iter().find(|k| k.id == o.id) {
            row.text = format!(
                "缺口 {}  {} → {}  {}",
                o.requested.saturating_sub(o.accepted),
                contract.from,
                contract.to,
                row.text
            );
            row = row
                .action("发货仓", Order::Locate(contract.from.clone()))
                .action("收货仓", Order::Locate(contract.to.clone()));
        }
        rows.push(row)
    }
}
fn equipment(h: &MapHost, v: &MapView, j: Option<&JointView>, rows: &mut Vec<Row>) {
    if let Some(a) = &v.army {
        let technology = h.technology().unwrap();
        for u in &a.units {
            let t = &h.templates().unwrap()[&u.template];
            let mut text = format!(
                "{}  {}  装备 {}/{}  速度 {} km/h",
                t.name, u.template, u.equipment, u.required_equipment, t.speed_kmh
            );
            for p in &t.components {
                text.push_str(&format!(
                    "  {} {} 人 / {} 件",
                    p.role, p.personnel, p.equipment
                ))
            }
            if let Some(b) = h.definitions().battle() {
                let p = &b.profiles[&u.template];
                text.push_str(&format!(
                    "  火力 {}  防御 {}  携行上限 {}",
                    p.fire,
                    p.defense,
                    stores(p.carry)
                ))
            }
            rows.push(Row::new(&u.name, text));
            let Some(tech) = &technology else { continue };
            let Some(current) = tech.issued.iter().find(|e| e.unit == u.key) else {
                continue;
            };
            rows.push(Row::new(
                &u.name,
                format!(
                    "现役 {} × {}  火力 {} bp  防御 {} bp",
                    current.model, current.quantity, current.fire_bp, current.defense_bp
                ),
            ));
            if let Some(s) = tech.shipments.iter().find(|s| s.unit == u.id) {
                let route = s
                    .path
                    .iter()
                    .map(|id| h.region_key(*id))
                    .collect::<Vec<_>>()
                    .join(" → ");
                rows.push(Row::new(
                    "装备调拨",
                    format!(
                        "{} × {}  {route}  第 {} 时抵达  第 {} 时就绪",
                        s.model, s.quantity, s.arrival, s.ready
                    ),
                ));
                continue;
            }
            for (origin, stock) in &tech.stock {
                for (model, &n) in stock {
                    if n == 0
                        || !h.definitions().technology().unwrap().models[model]
                            .templates
                            .contains(&u.template)
                    {
                        continue;
                    }
                    let same = *model == current.model;
                    let quantity = if same {
                        n.min(u.required_equipment.saturating_sub(u.equipment))
                    } else {
                        u.required_equipment
                    };
                    if quantity == 0 || n < quantity {
                        continue;
                    }
                    rows.push(
                        Row::new(
                            &u.name,
                            format!("{origin}  库存 {model} × {n}  调拨 {quantity}"),
                        )
                        .action(
                            if same { "补充" } else { "换装" },
                            Order::Research(TechOrder::Equip {
                                unit: u.key.clone(),
                                origin: origin.clone(),
                                model: model.clone(),
                                quantity,
                            }),
                        ),
                    )
                }
            }
        }
    }
    if let Some(j) = j {
        let b = h.definitions().joint().unwrap();
        for (k, g) in &j.groups {
            let p = &b.platforms[&g.model];
            let mut text = format!(
                "{} × {}  {}  乘员 {}  耐久 {}  火力 {}  防御 {}  侦测 {}  运力 {}  对地 {}",
                g.model,
                g.count,
                match p.class {
                    Class::Capital => "主力舰",
                    Class::Cruiser => "巡洋舰",
                    Class::Destroyer => "驱逐舰",
                    Class::Submarine => "潜艇",
                    Class::Transport => "运输舰",
                    Class::Fighter => "战斗机",
                    Class::Support => "支援机",
                    Class::Bomber => "轰炸机",
                    Class::Recon => "侦察机",
                },
                p.crew,
                p.durability,
                p.fire,
                p.defense,
                p.detection,
                p.lift,
                p.strike
            );
            if let Some(r) = &g.refit {
                text.push_str(&format!("  换装 {} 第 {} 时完成", r.model, r.ready))
            }
            rows.push(Row::new(k, text).illustrated(match p.class {
                Class::Capital => "capital_ship",
                Class::Cruiser => "cruiser_ship",
                Class::Destroyer => "escort_ship",
                Class::Submarine => "sub_boat",
                Class::Transport => "cargo_ship",
                Class::Fighter => "fighter",
                Class::Support => "strike_plane",
                Class::Bomber => "bomber",
                Class::Recon => "scout_plane",
            }));
            if g.refit.is_none() && g.count > 0 {
                for (id, q) in &b.platforms {
                    if *id != g.model && q.class == p.class && q.crew == p.crew {
                        rows.push(
                            Row::new(
                                k,
                                format!(
                                    "候选型号 {id}  火力 {}  防御 {}  航程 {} 时  油耗 {}",
                                    q.fire, q.defense, q.range, q.fuel
                                ),
                            )
                            .action(
                                "换装",
                                Order::Joint(JointOrder::Refit {
                                    unit: k.clone(),
                                    model: id.clone(),
                                }),
                            ),
                        )
                    }
                }
            }
        }
    }
}

impl Board {
    pub(super) fn check_command(&mut self, tab: usize) {
        let before = self.host().view().unwrap();
        let joint = self.host().joint().unwrap();
        assert!(self.office_input(&default(), Some(Vec2::new(1180., 697.)), 0.));
        assert!(self.office.command && self.office.active);
        for i in 0..TABS.len() {
            self.office_click(Vec2::new(75. + 176. * i as f32, 90.));
            assert_eq!(self.office.tab, i);
            self.office_click(Vec2::new(70., FIRST));
            assert!(self.office.detail.is_some());
            self.leave_office();
        }
        let launch = if joint.is_some() {
            Some((3, "登陆"))
        } else if self.battle().is_some() {
            Some((0, "进攻"))
        } else {
            None
        };
        if let Some((section, label)) = launch {
            self.office_tab(section);
            let i = self
                .office
                .rows
                .iter()
                .position(|r| r.buttons.first().is_some_and(|(n, _)| *n == label))
                .expect("exercise order");
            self.office.page = i / COUNT;
            self.office_click(Vec2::new(982., FIRST + 59. * (i % COUNT) as f32));
            self.advance(1);
            assert_eq!(self.view().tick, before.tick + 1, "{}", self.message);
            if tab == 4 || tab == 5 {
                self.advance(8)
            }
            self.office_tab(5);
            assert!(self.office.rows.iter().any(|r| r.text.contains("口粮")));
            self.office_tab(4);
            assert!(self.office.rows.iter().any(|r| r.text.contains("阵亡")));
        }
        self.leave_office();
        let after = self.host().view().unwrap();
        let missions = self.host().joint().unwrap();
        let g = &mut self.games[self.current];
        let checkpoint = g.save.with_extension("probe.json");
        g.host.save(&checkpoint).unwrap();
        g.host.load(&g.save).unwrap();
        self.refresh(Ok(()), "");
        self.reset_army();
        assert_eq!(self.view(), &before);
        assert_eq!(self.host().joint().unwrap(), joint);
        if (3..=5).contains(&tab) {
            self.games[self.current].host.load(&checkpoint).unwrap();
            self.refresh(Ok(()), "");
            assert_eq!(self.view(), &after);
            assert_eq!(self.host().joint().unwrap(), missions);
        }
        self.office.command = true;
        self.office_tab(tab);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host(path: &str, country: &str) -> MapHost {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packs")
            .join(path);
        let mut h = MapHost::for_strategy(game_content::load_packs(&[p]).unwrap()).unwrap();
        h.switch(country).unwrap();
        h
    }
    fn rows(h: &MapHost, tab: usize) -> Vec<Row> {
        records(h, &h.view().unwrap(), tab)
    }
    fn command(h: &MapHost, tab: usize, label: &str) -> Order {
        rows(h, tab)
            .into_iter()
            .flat_map(|r| r.buttons)
            .find(|(n, _)| *n == label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .1
    }
    #[test]
    fn landing_supply_and_results_share_one_campaign() {
        let mut h = host("sample.joint", "demo:a");
        let landing = command(&h, 3, "登陆");
        assert_eq!(h.govern(landing.clone()).unwrap(), Decision::Applied);
        let before = h.joint().unwrap();
        assert_ne!(h.govern(landing).unwrap(), Decision::Applied);
        assert_eq!(h.joint().unwrap(), before);
        assert_eq!(h.view().unwrap().tick, 1);
        h.step(8).unwrap();
        assert!(
            rows(&h, 4)
                .iter()
                .any(|r| r.title.contains("登陆成功") && r.text.contains("demo:beach"))
        );
        assert!(
            rows(&h, 5)
                .iter()
                .any(|r| r.title == "demo:passage" && r.text.contains("demo:sound"))
        );
        assert!(rows(&h, 6).iter().any(|r| r.text.contains("demo:fighter")));
        h.switch("demo:b").unwrap();
        for tab in 0..7 {
            assert!(
                !rows(&h, tab)
                    .iter()
                    .any(|r| r.title == "demo:a_fighter" || r.text.contains("demo:a_fighter"))
            )
        }
    }
    #[test]
    fn naval_air_and_recall() {
        let mut h = host("sample.joint", "demo:a");
        for (t, n) in [(1, "制海"), (2, "侦察"), (3, "召回")] {
            let o = command(&h, t, n);
            assert_eq!(h.govern(o).unwrap(), Decision::Applied)
        }
        assert_eq!(h.view().unwrap().tick, 3)
    }
    #[test]
    fn channel_attack_and_loadout() {
        let mut h = host("sample.northsea/channel.toml", "ns:fra");
        let order = command(&h, 0, "进攻");
        assert_eq!(h.govern(order).unwrap(), Decision::Applied);
        h.step(24).unwrap();
        assert!(rows(&h, 4).iter().any(|r| r.text.contains("阵亡")));
        assert!(rows(&h, 5).iter().any(|r| r.text.contains("累计消耗")));
        assert!(rows(&h, 6).iter().any(|r| r.text.contains("现役")));
        assert!(rows(&h, 1)[0].buttons.is_empty());
    }
    #[test]
    fn attack_can_withdraw_during_advance() {
        let mut h = host("sample.northsea/channel.toml", "ns:fra");
        let attack = command(&h, 0, "进攻");
        assert_eq!(h.govern(attack).unwrap(), Decision::Applied);
        let retreat = command(&h, 0, "撤退");
        assert_eq!(h.govern(retreat).unwrap(), Decision::Applied);
    }
    #[test]
    fn no_invented_missions() {
        for (path, country) in [
            ("base", "base:birch"),
            ("ember.isles", "ember.isles:aurora"),
        ] {
            let h = host(path, country);
            for tab in 0..7 {
                assert!(rows(&h, tab).iter().all(|r| r.buttons.is_empty()))
            }
        }
    }
}
