//! Selection is local. Every order and preview is resolved by the map host.
use super::*;
use game_session::{
    Decision,
    map_view::{
        ArmyOrder as Order, BattleView, Force, FormationView, Posture, RegionId, Site, UnitId,
    },
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Orders {
    selected: Option<UnitId>,
    group: bool,
    template: Option<String>,
    anchors: BTreeMap<String, Vec2>,
}
fn reason(d: Decision) -> &'static str {
    match d {
        Decision::Applied => "军令已确认",
        Decision::Busy => "任务进行中，按 X 停止",
        Decision::NoRoute => "没有可通行的己方路线",
        Decision::NotTogether => "编组成员须在同一地区集结",
        Decision::TooLate => "剩余时间不足",
        Decision::Unauthorized => "无指挥权或没有可用成员",
        _ => "军令无效，请检查编制与驻地",
    }
}
impl Board {
    pub(super) fn host(&self) -> &MapHost {
        &self.games[self.current].host
    }
    pub(super) fn battle(&self) -> Option<&BattleView> {
        self.view().army.as_ref()?.battle.as_ref()
    }
    pub(super) fn formation(&self) -> Option<&FormationView> {
        let id = self.orders.selected?;
        self.view()
            .army
            .as_ref()?
            .units
            .iter()
            .find(|u| u.id == id && u.personnel > 0)
    }
    pub(super) fn reset_army(&mut self) {
        let Some(a) = &self.view().army else { return };
        self.orders.selected = a
            .units
            .iter()
            .filter(|u| u.personnel > 0)
            .min_by_key(|u| self.demo && u.key != "ns:unit_22")
            .map(|u| u.id);
        self.orders.group = false;
        self.orders.template = None;
    }
    pub(super) fn setup_army(&mut self) {
        if self.view().army.is_none() {
            return;
        }
        // Nearest interior pixel to the centroid, even for concave districts.
        let width = self.atlas.raster.size[0] as usize;
        let mut sums = vec![(Vec2::ZERO, 0u32); self.atlas.features.len() + 1];
        let point = |i: usize| Vec2::new((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
        for (i, &k) in self.atlas.raster.pixels.iter().enumerate() {
            let acc = &mut sums[k as usize];
            acc.0 += point(i);
            acc.1 += 1;
        }
        let mut best = vec![(f32::INFINITY, Vec2::ZERO); sums.len()];
        for (i, &k) in self.atlas.raster.pixels.iter().enumerate() {
            let (sum, n) = sums[k as usize];
            let d = point(i).distance_squared(sum / n as f32);
            if d < best[k as usize].0 {
                best[k as usize] = (d, point(i));
            }
        }
        for (i, f) in self.atlas.features.iter().enumerate() {
            self.orders.anchors.insert(f.id.clone(), best[i + 1].1);
        }
        self.reset_army();
        if self.demo {
            self.selected = self.index("ns:r_dover");
        }
        self.message = "点击目标地区，再按 G 进驻".into();
        if self.battle().is_some() {
            self.setup_battle();
        }
        if std::env::args().any(|a| a == "--army-smoke") {
            assert!(self.army_key(KeyCode::KeyQ));
            assert!(self.army_key(KeyCode::KeyG));
            self.advance(5);
            let u = self.formation().unwrap();
            assert_eq!(u.march.as_ref().unwrap().legs.len(), 3);
            assert_eq!(self.host().region_key(u.position), "ns:r_london");
            let path = Path::new("output/army-smoke.json");
            self.host().save(path).unwrap();
            self.advance(24);
            assert_eq!(self.formation().unwrap().posture, Posture::Garrison);
            assert_eq!(
                self.host().region_key(self.formation().unwrap().position),
                "ns:r_dover"
            );
            self.games[self.current].host.load(path).unwrap();
            self.refresh(Ok(()), "军团行军中   ·   已恢复存档");
            assert_eq!(self.view().tick, 6);
            assert_eq!(self.view().regions["ns:r_london"].units, 3);
            assert_eq!(self.formation().unwrap().fatigue_bp, 60);
        }
    }
    fn anchor(&self, id: RegionId) -> Vec2 {
        self.cam
            .screen(self.orders.anchors[self.host().region_key(id)])
    }
    pub(super) fn markers(&self) -> Vec<(RegionId, Vec2, usize)> {
        let Some(a) = &self.view().army else {
            return vec![];
        };
        let mut stacks = BTreeMap::new();
        for u in a.units.iter().filter(|u| u.personnel > 0) {
            *stacks.entry(u.position.0).or_insert(0) += 1;
        }
        stacks
            .into_iter()
            .filter_map(|(i, n)| {
                let p = self.anchor(RegionId(i));
                let d = Vec2::new(22., 13.);
                (self.map_input(p - d) && self.map_input(p + d)).then_some((RegionId(i), p, n))
            })
            .collect()
    }
    pub(super) fn counter_click(&mut self, p: Vec2) -> bool {
        for (id, s, _) in self.markers() {
            if (s - p).abs().cmple(Vec2::new(22., 13.)).all() {
                self.cycle_unit(1, Some(id));
                return true;
            }
        }
        false
    }
    fn cycle_unit(&mut self, delta: i32, region: Option<RegionId>) {
        let v = self.view().army.as_ref().unwrap();
        let ids = v
            .units
            .iter()
            .filter(|u| u.personnel > 0 && region.is_none_or(|r| r == u.position))
            .map(|u| u.id)
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return;
        }
        let i = ids
            .iter()
            .position(|id| Some(*id) == self.orders.selected)
            .map_or(0, |i| {
                (i as i32 + delta).rem_euclid(ids.len() as i32) as usize
            });
        self.orders.selected = Some(ids[i]);
        self.orders.group = false;
        self.orders.template = None;
        self.message = "选择目标地区下达军令".into();
        self.dirty = true;
    }
    fn force(&self, u: &FormationView) -> Force {
        if self.orders.group
            && let Some(h) = &u.hq
        {
            Force::Command(h.clone())
        } else {
            Force::Unit(u.id)
        }
    }
    fn issue(&mut self, order: Order) {
        if self.host().clocked() {
            self.queue_order(game_session::map_view::StrategyOrder::Army(order), "军令");
            self.orders.template = None;
            return;
        }
        let r = self.games[self.current].host.issue(order);
        match r {
            Ok(d) => self.refresh(Ok(()), reason(d)),
            Err(e) => self.refresh(Err(e), ""),
        }
        self.orders.template = None;
    }
    pub(super) fn army_key(&mut self, k: KeyCode) -> bool {
        if self.view().army.is_none() {
            return false;
        }
        match k {
            KeyCode::Period => {
                self.advance(1);
                return true;
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                self.cycle_unit(if k == KeyCode::ArrowUp { -1 } else { 1 }, None);
                return true;
            }
            _ => {}
        }
        let Some(u) = self.formation() else {
            return false;
        };
        let id = u.id;
        let a = self.view().army.as_ref().unwrap();
        let order = match k {
            KeyCode::KeyA if self.battle().is_some() => {
                let Some(to) = self.key(self.selected).and_then(|s| self.host().region(s)) else {
                    self.message = "请选择陆区".into();
                    return true;
                };
                Order::Attack {
                    force: self.force(u),
                    to,
                }
            }
            KeyCode::KeyW if self.battle().is_some() => Order::Withdraw(id),
            KeyCode::KeyQ => {
                self.orders.group =
                    !self.orders.group && u.hq.is_some() && u.posture != Posture::Reserve;
                self.message = if self.orders.group {
                    "已选上级编组，预备队除外"
                } else {
                    "单独指挥"
                }
                .into();
                return true;
            }
            KeyCode::KeyM | KeyCode::KeyG => {
                let Some(to) = self.key(self.selected).and_then(|s| self.host().region(s)) else {
                    self.message = "请选择陆区".into();
                    return true;
                };
                let force = self.force(u);
                if u.position == to && k == KeyCode::KeyG {
                    Order::Post {
                        force,
                        posture: Posture::Garrison,
                    }
                } else {
                    if let Err(d) = self.host().preview(force.clone(), to) {
                        self.message = reason(d).into();
                        return true;
                    }
                    Order::March {
                        force,
                        to,
                        garrison: k == KeyCode::KeyG,
                    }
                }
            }
            KeyCode::KeyX => {
                if u.march.is_some() || u.reform_until.is_some() {
                    Order::Stop(id)
                } else {
                    Order::Post {
                        force: self.force(u),
                        posture: Posture::Ready,
                    }
                }
            }
            KeyCode::KeyV => {
                let posture = if u.posture == Posture::Reserve {
                    Posture::Ready
                } else {
                    Posture::Reserve
                };
                self.orders.group = false;
                Order::Post {
                    force: Force::Unit(id),
                    posture,
                }
            }
            KeyCode::KeyH => {
                let next =
                    u.hq.as_ref()
                        .and_then(|h| a.commands.iter().position(|c| c.id == *h))
                        .map_or(0, |i| i + 1);
                let hq = a.commands.get(next).map(|c| c.id.clone());
                self.orders.group = false;
                Order::Assign { unit: id, hq }
            }
            KeyCode::KeyB => {
                let templates = self.host().templates().unwrap();
                let current = self.orders.template.as_ref().unwrap_or(&u.template);
                let next = templates.keys().position(|s| s == current).unwrap_or(0) + 1;
                self.orders.template = templates.keys().nth(next % templates.len()).cloned();
                return true;
            }
            KeyCode::Enter => {
                let Some(template) = self.orders.template.clone() else {
                    return false;
                };
                Order::Reform { unit: id, template }
            }
            KeyCode::KeyS | KeyCode::KeyJ => {
                let split = k == KeyCode::KeyS;
                let (personnel, equipment) = if split {
                    (u.personnel / 2, u.equipment / 2)
                } else {
                    (u.personnel, u.equipment)
                };
                let Some(z) = a.units.iter().find(|z| {
                    z.id != id
                        && z.hq == u.hq
                        && z.position == u.position
                        && z.march.is_none()
                        && z.reform_until.is_none()
                        && (z.personnel == 0) == split
                        && z.establishment >= z.personnel + personnel
                        && z.required_equipment >= z.equipment + equipment
                        && personnel > 0
                }) else {
                    self.message = "同驻地同编组没有合适接收单位".into();
                    return true;
                };
                Order::Transfer {
                    from: id,
                    to: z.id,
                    personnel,
                    equipment,
                }
            }
            _ => return false,
        };
        self.issue(order);
        true
    }
    pub(super) fn army_panel(&self, c: &mut Canvas) {
        if let Some(b) = self.battle() {
            self.battle_panel(b, c);
            return;
        }
        let a = self.view().army.as_ref().unwrap();
        c.label(
            958.,
            45.,
            19.,
            GREEN,
            format!(
                "陆军指挥    /    {} 支",
                a.units.iter().filter(|u| u.personnel > 0).count()
            ),
        );
        c.rect(958., 68., 280., 1., 0x40555b);
        let Some(u) = self.formation() else {
            c.label(958., 110., 17., DIM, "当前席位无部队   ·   C 切换");
            return;
        };
        let v = self.view();
        let tick = v.tick;
        let template = &self.host().templates().unwrap()[&u.template];
        let hq = a.commands.iter().find(|h| Some(&h.id) == u.hq.as_ref());
        let hq_name = hq.map_or("独立", |h| &h.name);
        let status = if let Some(m) = &u.march {
            if m.legs[0].depart > tick {
                "集结"
            } else {
                "行军"
            }
        } else if u.reform_until.is_some() {
            "改编"
        } else {
            match u.posture {
                Posture::Ready => "待命",
                Posture::Garrison => "驻防",
                Posture::Reserve => "预备",
            }
        };
        c.label(
            958.,
            97.,
            21.,
            PAPER,
            format!("{}  ·  {}", u.name, template.name),
        );
        c.label(
            958.,
            130.,
            16.,
            GOLD,
            format!(
                "{hq_name}   /   {status}   /   {}",
                self.name(self.host().region_key(u.position))
            ),
        );
        c.label(
            958.,
            163.,
            15.,
            PAPER,
            format!(
                "人员  {} / {}     装备  {} / {}",
                u.personnel, u.establishment, u.equipment, u.required_equipment
            ),
        );
        for (i, (name, n, col)) in [
            ("实力", u.strength_bp, GREEN),
            ("组织", u.organization_bp, 0x8fc6e1),
            ("疲劳", u.fatigue_bp, GOLD),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 958. + i as f32 * 97.;
            c.label(
                x,
                193.,
                14.,
                DIM,
                format!("{} {:.1}%", name, f32::from(n) / 100.),
            );
            c.rect(x, 209., 84., 5., 0x38505a);
            c.rect(x, 209., 84. * n as f32 / 10000., 5., col);
        }
        let force = self.force(u);
        let largest = if let Some(m) = &u.march {
            a.units.iter().find(|v| v.id == m.largest).unwrap_or(u)
        } else if self.orders.group {
            hq.and_then(|h| h.largest)
                .and_then(|id| a.units.iter().find(|v| v.id == id))
                .unwrap_or(u)
        } else {
            u
        };
        let title = if self.orders.group {
            format!("编组 {} 支", hq.unwrap().members.len())
        } else {
            "单独指挥".into()
        };
        c.label(
            958.,
            241.,
            16.,
            GREEN,
            format!("{title}    最大编制  {}", largest.name),
        );
        c.label(
            958.,
            267.,
            15.,
            DIM,
            format!(
                "协调 {}%    集结 {} 时    展开 {} 时",
                largest.scale.coordination_bp / 100,
                largest.scale.muster_hours,
                largest.scale.deploy_hours
            ),
        );
        c.rect(958., 289., 280., 1., 0x40555b);
        let dest = self.key(self.selected).and_then(|s| self.host().region(s));
        let preview = dest.map(|to| self.host().preview(force, to));
        let active = u
            .march
            .as_ref()
            .or_else(|| preview.as_ref().and_then(|p| p.as_ref().ok()));
        let (line1, line2) = if let Some(end) = u.reform_until {
            (
                format!("改编剩余 {} 小时", end - tick),
                "完成前保留原编制与人装".into(),
            )
        } else if let Some(k) = &self.orders.template {
            let t = &self.host().templates().unwrap()[k];
            let (n, e) = t.strength();
            (
                format!("拟改编  {}   {n} 人 / {e} 套", t.name),
                "Enter 确认    24 小时    不补人装".into(),
            )
        } else if let Some(m) = active {
            let last = m.legs.last().unwrap();
            let mut km = 0u64;
            for leg in m.legs.iter().filter(|l| l.arrive > tick) {
                let start = self.anchor(leg.from);
                let end = self.anchor(leg.to);
                let len = start.distance(end);
                c.route(
                    start,
                    if len > 55. {
                        end - (end - start) * 25. / len
                    } else {
                        end
                    },
                    self.map_area(),
                );
                let progress = tick.saturating_sub(leg.depart)
                    * u64::from(m.speed_kmh)
                    * u64::from(leg.speed_bp)
                    / 10000;
                km += u64::from(leg.km).saturating_sub(progress);
            }
            (
                format!(
                    "{}  →  {}",
                    if u.march.is_some() {
                        "执行中"
                    } else {
                        "路线预览"
                    },
                    self.name(self.host().region_key(last.to))
                ),
                format!(
                    "{} km   ·   {} km/h   ·   约 {} 小时",
                    km,
                    m.speed_kmh,
                    last.arrive - tick
                ),
            )
        } else if u.posture == Posture::Garrison && dest == Some(u.position) {
            let guards = a.garrisons.iter().find(|v| v.region == u.position).unwrap();
            (
                format!(
                    "驻防 {} 小时   ·   共 {} 支",
                    tick - u.since,
                    guards.members.len()
                ),
                format!(
                    "驻军 {} 人    装备 {} 套",
                    guards.personnel, guards.equipment
                ),
            )
        } else {
            let status = if dest == Some(u.position) {
                "原地驻防可按 G"
            } else {
                preview
                    .and_then(|p| p.err())
                    .map_or("请选择己方陆区", reason)
            };
            ("等待指令".into(), status.into())
        };
        c.label(958., 317., 17., GOLD, line1);
        c.label(958., 345., 15., PAPER, line2);
        c.rect(958., 367., 280., 1., 0x40555b);
        for (i, s) in [
            "↑↓  选部队      Q  单位 / 编组",
            "M  行军           G  到达后驻防",
            "X  停止           V  预备 / 归队",
            "H  换上级        B  预览改编",
            "S  对半拆分     J  并入友军",
            ".  一小时        空格  结算日",
            "T  调速    C  换席    F5 / F9  存读",
        ]
        .iter()
        .enumerate()
        {
            c.label(958., 393. + 27. * i as f32, 15., PAPER, *s);
        }
    }
    pub(super) fn counters(&self, c: &mut Canvas, used: &mut Vec<Rect>) {
        for (id, p, count) in self.markers() {
            let on = self.formation().is_some_and(|u| u.position == id);
            let col = if on { GOLD } else { GREEN };
            used.push(Rect::from_center_size(p, Vec2::new(48., 30.)));
            if self.strategy {
                let garrison = self
                    .view()
                    .army
                    .as_ref()
                    .unwrap()
                    .garrisons
                    .iter()
                    .any(|g| g.region == id);
                c.plate(
                    if on {
                        "place_label_selected"
                    } else {
                        "place_label"
                    },
                    [p.x - 22., p.y - 13., 44., 26.],
                    3.4,
                );
                c.picture(
                    if garrison { "garrison" } else { "army" },
                    [p.x - 18., p.y - 10., 20., 20.],
                    4.,
                );
                c.label(p.x + 3., p.y, 13., col, count.to_string());
                continue;
            }
            c.rect(p.x - 22., p.y - 13., 44., 26., INK);
            c.rect(p.x - 19., p.y - 10., 38., 20., col);
            let mark = if self
                .view()
                .army
                .as_ref()
                .unwrap()
                .garrisons
                .iter()
                .any(|g| g.region == id)
            {
                self.skin.text("ui:garrison", "驻")
            } else {
                self.skin.text("ui:land", "陆")
            };
            c.label(p.x - 15., p.y, 14., INK, format!("{mark} {count}"));
        }
    }
}

impl Board {
    fn setup_battle(&mut self) {
        self.layer = 1;
        if self.demo {
            self.selected = self.index("ns:r_bel1");
        }
        if self.demo
            && let Some(u) = self.formation()
        {
            let center = self.orders.anchors[self.host().region_key(u.position)];
            self.cam.scale = self.cam.fit * 2.2;
            self.cam.offset = Vec2::new(380., 401.) - center * self.cam.scale;
        }
        self.message = if self.selected == 0 {
            "点击目标地区，再按 A 进攻".into()
        } else {
            "已选演练目标，按 A 进攻".into()
        };
        if std::env::args().any(|a| a == "--battle-smoke") {
            assert!(self.army_key(KeyCode::KeyA));
            self.advance(9);
            let v = self.battle().unwrap();
            assert!(v.units[0].contact.is_some() && v.units[0].losses.wounded > 0);
            let path = Path::new("output/battle-smoke.json");
            self.host().save(path).unwrap();
            self.advance(14);
            assert_eq!(self.view().regions["ns:r_bel1"].controller, "ns:fra");
            assert_eq!(self.view().regions["ns:r_bel1"].owner, "ns:bel");
            assert_eq!(self.battle().unwrap().occupations.len(), 1);
            let game = &mut self.games[self.current];
            game.host.load(path).unwrap();
            self.refresh(Ok(()), "已恢复交战现场   ·   小时 10");
            assert_eq!(self.view().regions["ns:r_bel1"].controller, "ns:bel");
            assert_eq!(self.view().tick, 10);
        }
    }
    fn battle_panel(&self, b: &BattleView, c: &mut Canvas) {
        let coral = 0xff9977;
        let v = self.view();

        let state = if b.active {
            "陆战进行中"
        } else {
            "停止交战"
        };
        c.label(
            958.,
            45.,
            18.,
            GREEN,
            format!("{state}     /     战线 {} 段", b.front.len()),
        );
        c.rect(958., 68., 280., 1., 0x40555b);
        let mut totals = [0u64; 3];
        for s in &b.units {
            totals[0] += s.losses.dead;
            totals[1] += s.losses.wounded;
            totals[2] += s.losses.prisoners;
        }
        c.label(
            958.,
            422.,
            15.,
            DIM,
            format!(
                "本席   阵亡 {}    伤病 {}    被俘 {}",
                totals[0], totals[1], totals[2]
            ),
        );
        c.label(
            958.,
            450.,
            15.,
            DIM,
            format!(
                "在途补给   {} / {} / {}",
                b.inbound[0], b.inbound[1], b.inbound[2]
            ),
        );
        c.rect(958., 469., 280., 1., 0x40555b);
        for (j, line) in [
            "↑↓ 选部队    Q 编组    C 换席",
            "A 进攻    W 撤退    G 驻防    M 行军",
            ". 一小时    空格 日结    T 调速",
            "F5 保存    F9 读档    Home 全景",
        ]
        .iter()
        .enumerate()
        {
            c.label(958., 488. + j as f32 * 25., 15., PAPER, *line);
        }
        let Some(u) = self.formation() else {
            c.label(958., 112., 17., PAPER, "当前席位无可指挥陆军");
            return;
        };
        let r = b.units.iter().find(|s| s.id == u.id).unwrap();
        let name = |region| self.name(self.host().region_key(region));
        c.label(
            958.,
            98.,
            21.,
            PAPER,
            format!(
                "{}  ·  {}",
                u.name,
                if self.orders.group {
                    "编组"
                } else {
                    &self.host().templates().unwrap()[&u.template].name
                }
            ),
        );
        let mut status = match u.posture {
            Posture::Ready => "待命",
            Posture::Garrison => "驻防",
            Posture::Reserve => "预备",
        }
        .to_owned();
        let mut detail = self
            .key(self.selected)
            .map_or("请选择相邻敌控区".into(), |k| {
                format!("目标   {}", self.name(k))
            });
        let mut highlight = GOLD;
        if let Some(x) = &r.contact {
            highlight = coral;
            status = if matches!(x.site, Site::Edge(..)) {
                "边界遭遇"
            } else if x.defending {
                "防守"
            } else {
                "进攻"
            }
            .into();
            detail = if r.trapped > 0 {
                format!("无路可退    低组织 {} / 3 时", r.trapped)
            } else if x.ready >= v.tick {
                format!("展开中    还需 {} 小时", x.ready + 1 - v.tick)
            } else if x.committed == 0 {
                "容量已满，等待投入".into()
            } else {
                format!("投入 {} 人     本时受击 {} 点", x.committed, r.hit)
            };
        } else if let Some(m) = &r.movement {
            status = if m.retreat {
                "撤退"
            } else if m.depart > v.tick {
                "集结"
            } else if r.satisfaction[2] == 0 {
                "缺油停驶"
            } else {
                "推进"
            }
            .into();
            detail = format!(
                "前往 {}     进度 {}%",
                name(m.to),
                m.progress * 100 / m.distance
            );
        } else if let Some(m) = &u.march {
            status = "行军".into();
            detail = format!(
                "前往 {}   还需 {} 时",
                name(m.legs.last().unwrap().to),
                m.legs.last().unwrap().arrive - v.tick
            );
            for l in m.legs.iter().filter(|l| l.arrive > v.tick) {
                c.route(self.anchor(l.from), self.anchor(l.to), self.map_area());
            }
        } else if let Some(end) = u.reform_until {
            status = "改编".into();
            detail = format!("还需 {} 小时", end - v.tick);
        } else if let Some(k) = &self.orders.template {
            detail = format!(
                "改编 {}   Enter 确认",
                self.host().templates().unwrap()[k].name
            );
        } else if let Some(d) = b.occupations.iter().rev().find(|d| d.region == u.position) {
            detail = format!(
                "第 {} 小时易主   归属 {}",
                d.tick,
                self.name(&v.regions[self.host().region_key(u.position)].owner)
            );
        }
        if let Some(m) = &r.movement {
            c.route(self.anchor(u.position), self.anchor(m.to), self.map_area());
        } else if r.contact.is_none()
            && let Some(to) = self.key(self.selected).and_then(|k| self.host().region(k))
            && b.front.iter().any(|f| f.own == u.position && f.enemy == to)
        {
            c.route(self.anchor(u.position), self.anchor(to), self.map_area());
        }
        c.label(
            958.,
            131.,
            16.,
            highlight,
            format!("{}    /    {status}", name(u.position)),
        );
        c.label(
            958.,
            161.,
            15.,
            PAPER,
            format!(
                "人员 {} / {}     装备 {} / {}",
                u.personnel, u.establishment, u.equipment, u.required_equipment
            ),
        );
        for (j, (title, value, col)) in [
            ("组织", u.organization_bp, GREEN),
            ("疲劳", u.fatigue_bp, GOLD),
            ("补给", *r.satisfaction.iter().min().unwrap(), 0x98cbec),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 958. + j as f32 * 96.;
            c.label(
                x,
                192.,
                14.,
                DIM,
                format!("{title} {:.1}%", value as f32 / 100.),
            );
            c.rect(x, 209., 85., 6., 0x40555b);
            if value > 0 {
                c.rect(x, 209., 85. * value as f32 / 10000., 6., col);
            }
        }
        c.label(958., 244., 16., highlight, detail);
        c.label(
            958.,
            274.,
            15.,
            PAPER,
            format!(
                "阵亡 {}    伤病 {}    归队 {}",
                r.losses.dead, r.losses.wounded, r.losses.recovered
            ),
        );
        c.label(
            958.,
            301.,
            15.,
            PAPER,
            format!(
                "装备   待修 {}   销毁 {}   被缴 {}",
                r.losses.repair, r.losses.destroyed, r.losses.seized
            ),
        );
        c.rect(958., 320., 280., 1., 0x40555b);
        for (j, label) in ["口粮", "消耗品", "燃料"].iter().enumerate() {
            let x = 958. + 96. * j as f32;
            c.label(x, 344., 14., DIM, *label);
            c.label(
                x,
                376.,
                21.,
                if r.satisfaction[j] < 8000 {
                    coral
                } else {
                    GREEN
                },
                r.stores[j].to_string(),
            );
        }
        c.rect(958., 399., 280., 1., 0x40555b);
    }
}
