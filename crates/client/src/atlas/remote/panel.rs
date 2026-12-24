use super::*;
pub(super) struct Action(pub String, pub Option<Command>);
const TABS: [&str; 5] = ["工程", "军令", "外交", "决策", "目标"];
const PER: usize = 6;
impl Link {
    pub(super) fn actions(&self, b: &Board) -> Vec<Action> {
        let mut rows = vec![];
        if !self.online {
            return rows;
        }
        let room = &self.room.as_ref().unwrap().lobby;
        let v = b.view();
        let c = b.host().definitions();
        let government = v.context.government;
        let mut line = |s: String, cmd: Option<Command>| rows.push(Action(s, cmd));
        if !room.started {
            for seat in &room.seats {
                let state = if seat.ready {
                    "已准备"
                } else if seat.online {
                    "在线"
                } else {
                    "等待加入"
                };
                line(format!("{}    {state}", b.name(&seat.country)), None);
            }
            return rows;
        }
        let submit = |order| v.context.prepare(order).ok();
        let dip = |order| submit(StrategyOrder::Diplomacy(order));
        let army = |order| submit(StrategyOrder::Army(order));
        let selected = b.key(b.selected).filter(|k| v.regions.contains_key(*k));
        match self.tab {
            0 => {
                if let Some(k) = selected.filter(|k| v.regions[*k].repair.is_some()) {
                    let region = b.host().region(k).unwrap();
                    for (title, value_bp) in
                        [("投入三成", 3000), ("投入六成", 6000), ("恢复生产", 0)]
                    {
                        line(
                            title.into(),
                            submit(StrategyOrder::Repair(region, value_bp)),
                        );
                    }
                } else {
                    line("请在地图选择本席控制区".into(), None);
                }
                if let Some(r) = c.corridor() {
                    line(
                        format!(
                            "工程点   {} → {}",
                            b.name(&r.source),
                            b.name(&r.destination)
                        ),
                        None,
                    );
                    line(format!("协作工地   {}", b.name(&r.workshop)), None);
                }
            }
            1 => {
                for u in v
                    .army
                    .iter()
                    .flat_map(|a| &a.units)
                    .filter(|u| u.personnel > 0 && !u.embarked)
                {
                    let force = Force::Unit(u.id);
                    line(
                        format!("{} · {}", u.name, b.name(b.host().region_key(u.position))),
                        None,
                    );
                    if u.march.is_some() {
                        line("停止行军".into(), army(ArmyOrder::Stop(u.id)));
                        continue;
                    }
                    if let Some(k) = selected {
                        let to = b.host().region(k).unwrap();
                        if to != u.position {
                            if v.regions[k].repair.is_some() {
                                line(
                                    "进驻选区".into(),
                                    army(ArmyOrder::March {
                                        force: force.clone(),
                                        to,
                                        garrison: true,
                                    }),
                                );
                            }
                            line(
                                "行军至选区".into(),
                                army(ArmyOrder::March {
                                    force: force.clone(),
                                    to,
                                    garrison: false,
                                }),
                            );
                        }
                    }
                    let (name, posture) = if u.posture == Posture::Garrison {
                        ("解除驻防", Posture::Ready)
                    } else {
                        ("就地驻防", Posture::Garrison)
                    };
                    line(name.into(), army(ArmyOrder::Post { force, posture }));
                }
            }
            2 => {
                if let Some(d) = &v.diplomacy {
                    for t in d.treaties.iter().rev() {
                        let revision = t.revision;
                        let digest = t.digest.clone();
                        let state = match t.status {
                            Status::Active => "生效",
                            Status::Draft => "草案",
                            Status::Proposed => "待签",
                            Status::Approved => "已签",
                            Status::Rejected => "拒绝",
                            Status::Terminated => "终止",
                            Status::Expired => "过期",
                            _ => "已处理",
                        };
                        let name = if t.terms.clauses.contains(&Clause::JointWorks) {
                            "联合修路及工场通行"
                        } else {
                            "双边协议"
                        };
                        line(format!("#{revision} {name} · {state}"), None);
                        match t.status {
                            Status::Draft => {
                                line("提案".into(), dip(Dip::Propose { revision, digest }))
                            }
                            Status::Proposed
                                if !t.signatures.iter().any(|s| s.government == government)
                                    && t.terms.parties.contains(&government) =>
                            {
                                line("签署".into(), dip(Dip::Approve { revision, digest }));
                                line("拒绝".into(), dip(Dip::Reject { revision }));
                            }
                            Status::Active => line(
                                "退出条约".into(),
                                dip(Dip::Exit {
                                    revision,
                                    breach: false,
                                }),
                            ),
                            _ => {}
                        }
                    }
                    for x in &d.relations {
                        let draft = |clauses| {
                            dip(Dip::Draft(Terms {
                                parties: vec![government, x.government],
                                public: false,
                                deadline: (v.tick + 72).min(v.end),
                                until: None,
                                clauses,
                            }))
                        };
                        if let Some(r) = c.corridor()
                            && v.regions[&r.source].repair.is_some()
                            && v.regions[&r.workshop].controller
                                == c.scenario().countries[x.country.0 as usize]
                            && !v.relief.as_ref().is_some_and(|r| r.cooperating)
                        {
                            line(
                                "联合修路".into(),
                                draft(vec![
                                    Clause::JointWorks,
                                    Clause::Passage {
                                        host: x.government.slot,
                                        guest: government.slot,
                                        region: b.host().region(&r.workshop).unwrap(),
                                    },
                                ]),
                            );
                        }
                        line(
                            format!(
                                "与{}结盟",
                                b.name(&c.scenario().countries[x.country.0 as usize])
                            ),
                            draft(vec![Clause::Alliance]),
                        );
                    }
                }
            }
            3 => {
                for e in v.events.iter().flat_map(|v| &v.pending) {
                    line(e.title.clone(), None);
                    for opt in e.options.iter().filter(|o| o.available) {
                        line(
                            opt.title.clone(),
                            submit(StrategyOrder::Event(e.instance, opt.index)),
                        );
                    }
                }
                for (i, id) in v.context.choices.iter().enumerate() {
                    line(
                        format!("选择政府 {}", id.slot),
                        submit(StrategyOrder::Side(i)),
                    );
                }
                for (name, order) in [
                    (
                        "委托库存调配",
                        ControlOrder::Delegate(Mandate {
                            stock_target: Some(100),
                            repair_max_bp: 1500,
                            ..default()
                        }),
                    ),
                    ("收回委托", ControlOrder::Manual),
                ] {
                    line(name.into(), submit(StrategyOrder::Control(order)));
                }
            }
            _ => {
                if let Some(r) = &v.campaign {
                    use game_protocol::campaign::Status::*;
                    for p in &r.progress {
                        let result = match p.status {
                            Won => "达成",
                            Lost => "失败",
                            Pending => "进行中",
                        };
                        let scope = if p.goal.component {
                            "条件"
                        } else if p.goal.country.is_some() {
                            "个人"
                        } else {
                            "共同"
                        };
                        line(format!("{scope} · {}  ·  {result}", p.goal.title), None);
                        let condition = b.goal_condition(p, r);
                        line(
                            format!(
                                "{}  {condition}  第{}天截止",
                                b.name(&p.goal.region),
                                p.goal.deadline
                            ),
                            None,
                        );
                        line(
                            format!(
                                "当前 {}    达标 {} / {} 天",
                                p.actual, p.days, p.goal.required_days
                            ),
                            None,
                        );
                    }
                }
            }
        }
        if rows.is_empty() {
            rows.push(Action("当前无可用记录".into(), None));
        }
        if v.tick == v.end {
            for r in &mut rows {
                r.1 = None;
            }
        }
        rows
    }
    pub(super) fn controls(&self, b: &Board) -> Vec<(&'static str, Command)> {
        if !self.online || b.view().tick == b.view().end {
            return vec![];
        }
        let room = &self.room.as_ref().unwrap().lobby;
        let seats = &room.seats;
        let Some(me) = seats.iter().find(|x| x.country == b.view().seat) else {
            return vec![];
        };
        let mut out = vec![];
        if !room.started {
            if me.ready {
                out.push(("取消准备", Command::Ready(false)));
            } else {
                out.push(("准备", Command::Ready(true)));
            }
            if me.host && seats.iter().all(|x| x.ready) {
                out.push(("开局", Command::Start));
            }
        } else if me.host || room.settings.shared_clock {
            if room.speed == 0 {
                out.push(("单步", Command::Step));
            }
            out.extend([
                ("暂停", Command::Speed(0)),
                ("1×", Command::Speed(1)),
                ("2×", Command::Speed(2)),
                ("4×", Command::Speed(4)),
            ]);
        }
        out
    }
    pub(super) fn click(&mut self, b: &mut Board, p: Vec2) {
        if p.y < 63. && (454. ..919.).contains(&p.x) {
            if let Some((_, cmd)) = self.controls(b).get(((p.x - 454.) / 93.) as usize) {
                self.send(cmd.clone());
            }
        } else if p.y >= 675. {
            if p.x < 500. {
                b.layer = (p.x as usize / 125).min(3);
            } else if p.x >= 1150. {
                self.reconnect();
            } else if (510. ..1110.).contains(&p.x) {
                self.tab = (p.x as usize - 510) / 120;
                self.page = 0;
            }
        } else if p.x >= 942. {
            let actions = self.actions(b);
            if (240. ..540.).contains(&p.y) {
                if let Some(Action(_, Some(cmd))) =
                    actions.get(self.page * PER + ((p.y - 240.) / 50.) as usize)
                {
                    self.send(cmd.clone());
                }
            } else if (541. ..585.).contains(&p.y) {
                self.page = if p.x < 1100. {
                    self.page.saturating_sub(1)
                } else {
                    (self.page + 1).min(actions.len().saturating_sub(1) / PER)
                };
            }
        } else if b.map_input(p) {
            b.selected = b.hit(p);
            self.page = 0;
        }
        b.dirty = true;
    }
    pub(in crate::atlas) fn draw(&self, b: &Board, c: &mut Canvas) {
        let v = b.view();
        c.plate("resource_bar", [5., 3., 919., 62.], 0.6);
        c.plate("resource_bar", [5., 675., 1270., 45.], 0.6);
        c.plate("sidebar", [930., 5., 342., 664.], 0.8);
        let title = format!("联机  /  {}", b.name(&v.seat));
        c.label(23., 33., strategy::fit(&title, 204., 20.), GOLD, title);
        c.label(
            238.,
            33.,
            16.,
            PAPER,
            format!("{}   {:02} 时", v.date, v.tick % 24),
        );
        for (i, (name, _)) in self.controls(b).iter().enumerate() {
            let x = 454. + 93. * i as f32;
            c.button("action_button", [x, 13., 89., 42.], false);
            c.label(x + 12., 33., 15., GREEN, *name);
        }
        for (i, name) in LAYERS.iter().enumerate() {
            let x = i as f32 * 125. + 10.;
            c.button("segment", [x, 680., 119., 35.], b.layer == i);
            c.label(x + 20., 697., 16., PAPER, *name);
        }
        for (i, name) in TABS.iter().enumerate() {
            let x = i as f32 * 120. + 510.;
            c.button("action_button", [x, 680., 116., 35.], self.tab == i);
            c.label(x + 38., 697., 16., GOLD, *name);
        }
        c.button("secondary_button", [1150., 680., 105., 35.], false);
        c.label(1164., 697., 15., PAPER, "F10 重连");
        let label = |c: &mut Canvas, y: f32, col: u32, text: String| {
            c.label(952., y, strategy::fit(&text, 292., 16.), col, text)
        };
        label(
            c,
            48.,
            GOLD,
            if self.online {
                format!("{}   ·   第 {} / {} 时", TABS[self.tab], v.tick, v.end)
            } else {
                "等待房间连接".into()
            },
        );
        label(
            c,
            623.,
            DIM,
            if self.busy {
                "等待服务器确认…".into()
            } else {
                self.notice.clone()
            },
        );
        if !self.online {
            return;
        }
        let seat = self.room.as_ref().unwrap();
        let room = &seat.lobby;
        let count = room.seats.iter().filter(|s| s.online).count();
        let phase = if v.tick == v.end {
            "已结束"
        } else if !room.started {
            "大厅"
        } else if room.paused {
            "已暂停"
        } else {
            "推进中"
        };
        label(
            c,
            72.,
            GREEN,
            format!("{count} 席在线    {phase}    速度 {}", room.speed),
        );
        if let Some(k) = b.key(b.selected)
            && let Some(a) = v.regions.get(k)
        {
            label(
                c,
                99.,
                PAPER,
                format!("{}   ·   {}", b.name(k), b.name(&a.controller)),
            );
            label(
                c,
                128.,
                DIM,
                a.stock.map_or("库存不可见".into(), |n| {
                    format!("库存 {n}    维修 {}%", a.repair.unwrap_or_default() / 100)
                }),
            );
        }
        if let Some(r) = &v.relief {
            let a = &r.account;
            label(
                c,
                164.,
                GOLD,
                format!(
                    "{}    工程 {} + {}",
                    if r.cooperating { "共建" } else { "独建" },
                    a.local,
                    a.foreign
                ),
            );
            label(
                c,
                194.,
                PAPER,
                format!(
                    "{}    在途 {}    签收 {}",
                    if r.guarded { "驻防中" } else { "待驻防" },
                    a.transit,
                    a.delivered
                ),
            );
        }
        if b.host().definitions().corridor().is_some() {
            label(c, 220., DIM, "Q 发货仓     W 前哨     E 工场".into());
        }
        let actions = self.actions(b);
        for (i, a) in actions.iter().skip(self.page * PER).take(PER).enumerate() {
            let y = 240. + 50. * i as f32;
            if a.1.is_some() {
                c.button("action_button", [947., y, 308., 44.], false);
            }
            label(
                c,
                y + 22.,
                if a.1.is_some() { GREEN } else { PAPER },
                a.0.clone(),
            );
        }
        label(
            c,
            562.,
            GOLD,
            format!(
                "＜ 上页     {} / {}     下页 ＞",
                self.page + 1,
                actions.len().div_ceil(PER).max(1)
            ),
        );
        if let Some(t) = seat.tickets.first() {
            label(
                c,
                595.,
                GREEN,
                format!(
                    "命令 {}    {}",
                    t.request,
                    t.receipt.map_or("等待推进".into(), |r| {
                        if r.decision == game_protocol::Decision::Applied {
                            "已执行".into()
                        } else {
                            format!("{:?}", r.decision)
                        }
                    })
                ),
            );
        }
    }
}
