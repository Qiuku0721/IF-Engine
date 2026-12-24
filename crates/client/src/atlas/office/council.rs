use super::*;
use game_session::map_view::{
    AutoStop, Clause, ControlOrder, DiplomaticOrder as Dip, Mandate, Status, Terms,
};

pub(super) const TABS: [&str; 7] = [
    "内阁职务",
    "外交关系",
    "条约谈判",
    "待决事件",
    "事件记录",
    "AI 委托",
    "决策回执",
];

fn offer(h: &MapHost, r: &mut Row, label: &'static str, order: Dip) {
    if matches!(h.preview_diplomacy(order.clone()), Ok(Decision::Applied)) {
        r.buttons.push((label, Order::Diplomacy(order)));
    }
}

fn foreign(h: &MapHost, v: &View, tab: usize, rows: &mut Vec<Row>) {
    let Some(d) = h.diplomacy().expect("valid seat") else {
        rows.push(Row::new(
            "未启用外交",
            "本剧本未配置外交规则。可使用 sample.joint 与 sample.diplomacy 组合。",
        ));
        return;
    };
    let countries = &h.definitions().scenario().countries;
    let name = |slot| {
        if slot == d.government.slot {
            "本国"
        } else {
            d.relations
                .iter()
                .find(|r| r.government.slot == slot)
                .map_or("未知", |r| countries[r.country.0 as usize].as_str())
        }
    };
    if tab == 1 {
        for x in &d.relations {
            let mut row = Row::new(
                name(x.government.slot),
                format!(
                    "{}    生效条约 {}    违约 {}    {}",
                    if x.opposed { "交战" } else { "非交战" },
                    x.agreements.len(),
                    x.breaches,
                    if x.recognized {
                        "已承认"
                    } else {
                        "未承认"
                    }
                ),
            );
            if v.end_tick - v.next_tick > 2 {
                for (label, clause) in [
                    ("互不侵犯", Clause::NonAggression),
                    ("中立", Clause::Neutrality),
                    ("结盟", Clause::Alliance),
                ] {
                    offer(
                        h,
                        &mut row,
                        label,
                        Dip::Draft(Terms {
                            parties: vec![d.government, x.government],
                            public: false,
                            deadline: (v.next_tick + 72).min(v.end_tick),
                            until: None,
                            clauses: vec![clause],
                        }),
                    );
                }
            }
            rows.push(row);
            if let Some(r) = h.definitions().corridor()
                && let Some(b) = &v.relief
                && !b.cooperating
                && v.next_tick + 2 < v.end_tick
            {
                let (host, guest) = if b.sponsor {
                    (x.government.slot, d.government.slot)
                } else {
                    (d.government.slot, x.government.slot)
                };
                let mut row = Row::new(
                    "跨境工程",
                    format!(
                        "{} 授予工程通行。签署后双方自定投入，退出保留已完工程。",
                        r.workshop
                    ),
                );
                offer(
                    h,
                    &mut row,
                    "联合修路",
                    Dip::Draft(Terms {
                        parties: vec![d.government, x.government],
                        public: false,
                        deadline: (v.next_tick + 72).min(v.end_tick),
                        until: None,
                        clauses: vec![
                            Clause::JointWorks,
                            Clause::Passage {
                                host,
                                guest,
                                region: h.region(&r.workshop).unwrap(),
                            },
                        ],
                    }),
                );
                if !row.buttons.is_empty() {
                    rows.push(row);
                }
            }
        }
        rows.push(Row::new(
            "起草说明",
            "点击条款起草双边非公开条约，签署期限最多 72 小时。转到「条约谈判」提案。",
        ));
        return;
    }
    for t in d.treaties.iter().rev() {
        let revision = t.revision;
        let parties = t
            .terms
            .parties
            .iter()
            .map(|g| name(g.slot))
            .collect::<Vec<_>>()
            .join(" / ");
        let clauses = t
            .terms
            .clauses
            .iter()
            .map(|c| match c {
                Clause::NonAggression => "互不侵犯".into(),
                Clause::Neutrality => "中立".into(),
                Clause::Alliance => "同盟".into(),
                Clause::JointWorks => "共同修路".into(),
                Clause::Passage {
                    host,
                    guest,
                    region,
                } => format!(
                    "{} 允许 {} 通行 {} ",
                    name(*host),
                    name(*guest),
                    h.region_key(*region)
                ),
                _ => format!("{c:?}"),
            })
            .collect::<Vec<String>>()
            .join("、");
        let state = match t.status {
            Status::Draft => "草案",
            Status::Proposed => "待签",
            Status::Approved => "已签待生效",
            Status::Active => "生效",
            Status::Terminated => "已终止",
            Status::Completed => "已履行",
            Status::Breached => "违约",
            Status::Expired => "过期",
            Status::Invalidated => "失效",
            Status::Superseded => "已修订",
            Status::Rejected => "已否决",
        };
        let mut row = Row::new(
            format!("#{revision}  {state}"),
            format!(
                "{clauses}   {parties}   已签 {}/{}   签署截止 {} h   {}   提案方 {}   有效至 {}   摘要 {}",
                t.signatures.len(),
                t.terms.parties.len(),
                t.terms.deadline,
                if t.terms.public {
                    "公开"
                } else {
                    "非公开"
                },
                name(t.author.slot),
                cap(t.terms.until),
                t.digest
            ),
        );
        let digest = t.digest.clone();
        match t.status {
            Status::Draft => {
                offer(h, &mut row, "提案", Dip::Propose { revision, digest });
                offer(h, &mut row, "撤销", Dip::Reject { revision });
            }
            Status::Proposed if t.terms.parties.contains(&d.government) => {
                offer(
                    h,
                    &mut row,
                    "签署",
                    Dip::Approve {
                        revision,
                        digest: digest.clone(),
                    },
                );
                offer(h, &mut row, "拒绝", Dip::Reject { revision });
                if t.terms.parties.len() == 2
                    && t.terms.clauses.contains(&Clause::JointWorks)
                    && t.terms.clauses.len() > 1
                {
                    let mut terms = t.terms.clone();
                    terms.clauses = vec![Clause::JointWorks];
                    offer(
                        h,
                        &mut row,
                        "仅共建",
                        Dip::Revise {
                            revision,
                            digest: digest.clone(),
                            terms,
                        },
                    );
                }
                if t.terms.parties.len() == 2
                    && matches!(
                        t.terms.clauses.as_slice(),
                        [Clause::NonAggression | Clause::Alliance]
                    )
                {
                    let mut terms = t.terms.clone();
                    terms.clauses = vec![Clause::Neutrality];
                    offer(
                        h,
                        &mut row,
                        "改中立",
                        Dip::Revise {
                            revision,
                            digest,
                            terms,
                        },
                    );
                }
            }
            Status::Active => offer(
                h,
                &mut row,
                "退出",
                Dip::Exit {
                    revision,
                    breach: false,
                },
            ),
            _ => {}
        }
        rows.push(row);
    }
}

fn mandate(order: &ControlOrder) -> String {
    let (kind, m) = match order {
        ControlOrder::Manual => return "人工接管".into(),
        ControlOrder::National(m) => ("国家 AI", m),
        ControlOrder::Delegate(m) => ("专项委托", m),
    };
    let mut items = vec![kind.to_owned()];
    if let Some(target) = m.stock_target {
        items.push(format!(
            "库存目标 {target}   修复上限 {:.2}%",
            f32::from(m.repair_max_bp) / 100.
        ));
    }
    if let Some(n) = m.production_limit {
        items.push(format!("生产限额 {n}"));
    }
    if let Some(n) = m.research_limit {
        items.push(format!("研究限额 {n}"));
    }
    if m.reserve > 0 {
        items.push(format!("保留资金 {}", m.reserve));
    }
    if let Some(t) = m.until {
        items.push(format!("截止 {t} h"));
    }
    if let Some(task) = &m.task {
        items.push(format!("任务 {task:?}"));
    }
    items.join("   ")
}

fn ai(h: &MapHost, v: &View, tab: usize, rows: &mut Vec<Row>) {
    let a = h.ai().expect("valid seat");
    use game_session::map_view::Domain;
    let region = |id: game_session::map_view::RegionId| {
        h.definitions().scenario().regions[id.0 as usize]
            .id
            .as_str()
    };
    let domain = |d: &Domain| match d {
        Domain::Region(id) => format!("修复 {}", region(*id)),
        Domain::Budget => "预算".into(),
        Domain::Research => "科研".into(),
        Domain::Task => "军事任务".into(),
    };
    let result = |d: Decision| {
        if d == Decision::Applied {
            "已获准".to_owned()
        } else {
            format!("未执行 {d:?}")
        }
    };
    if tab == 6 {
        for (order, r) in h.control_receipts().expect("valid seat") {
            rows.push(Row::new(
                format!("控制权  #{}", r.request),
                format!(
                    "{} h   {}   {}",
                    r.tick,
                    result(r.decision),
                    mandate(&order)
                ),
            ));
        }
        for x in a.recent.iter().rev() {
            let r = x.receipt;
            rows.push(Row::new(
                format!("AI  #{}", r.request),
                format!(
                    "{} h   {}    {}",
                    r.tick,
                    domain(&x.domain),
                    result(r.decision)
                ),
            ));
        }
        if let Some(d) = h.diplomacy().expect("valid seat") {
            for x in d.decisions.iter().rev() {
                rows.push(Row::new(
                    format!("外交  #{}", x.request),
                    format!(
                        "{} h   {}",
                        x.effective,
                        match x.applied {
                            Some(true) => "执行成功",
                            Some(false) => "未生效",
                            None => "等待结算",
                        }
                    ),
                ));
            }
            for t in d.treaties.iter().rev() {
                for s in &t.signatures {
                    rows.push(Row::new(
                        format!("条约 #{} 签字", t.revision),
                        format!(
                            "{} h   政府 {} 第 {} 代   请求 #{}    摘要 {}",
                            s.tick, s.government.slot, s.government.generation, s.request, s.digest
                        ),
                    ));
                }
            }
        }
        return;
    }
    let mut current = Row::new(
        "当前控制",
        a.active.as_ref().map_or("人工".into(), |c| {
            format!("#{}   {}", c.request, mandate(&c.order))
        }),
    );
    if a.active.is_some() || a.pending.is_some() {
        current = current.action("接管", Order::Control(ControlOrder::Manual));
    }
    rows.push(current);
    if let Some(c) = a.pending {
        rows.push(Row::new(
            format!("下小时  #{}", c.request),
            mandate(&c.order),
        ));
    }
    if v.next_tick + 1 < v.end_tick {
        let m = Mandate {
            stock_target: Some(20),
            repair_max_bp: 1000,
            ..Default::default()
        };
        rows.push(
            Row::new(
                "地区修复",
                "库存目标 20    修复上限 10%    持续至撤销或政府更替",
            )
            .action("委托", Order::Control(ControlOrder::Delegate(m.clone()))),
        );
        let national = Mandate {
            production_limit: v.policy.as_ref().map(|_| 100),
            research_limit: h.definitions().technology().map(|_| 10),
            ..m
        };
        rows.push(
            Row::new(
                "国家统筹",
                mandate(&ControlOrder::National(national.clone())),
            )
            .action("授权", Order::Control(ControlOrder::National(national))),
        );
    }
    if let Some(p) = a.plan {
        rows.push(Row::new(
            format!("{} h  计划", p.tick),
            format!(
                "义务 {}    内政 {}    可用 {}    危机 {}    目标 {}    周计划 {}",
                p.obligations,
                p.domestic,
                p.free,
                if p.crisis { "是" } else { "否" },
                p.goal.map_or("暂无".into(), |g| format!(
                    "{}  评分 {}",
                    region(g.region),
                    g.score
                )),
                p.weekly.map_or("暂无".into(), |w| format!("{} h", w.tick))
            ),
        ));
    }
    if !a.manual.is_empty() {
        rows.push(Row::new(
            "人工干预",
            a.manual.iter().map(domain).collect::<Vec<_>>().join("、"),
        ));
    }
}

pub(super) fn records(h: &MapHost, tab: usize) -> Vec<Row> {
    let v = h.domestic().expect("valid seat");
    let mut rows = vec![];
    match tab {
        0 => {
            governments(&v, &mut rows);
            cabinet(h, &v, &mut rows);
            if v.authority.cabinet.is_empty() {
                rows.push(Row::new("未启用内阁", "当前剧本未设置内阁名册。"));
            }
        }
        1 | 2 => foreign(h, &v, tab, &mut rows),
        3 => agenda(&v, &mut rows),
        4 => {
            if let Some(events) = &v.events {
                for e in events.recent.iter().rev() {
                    rows.push(Row::new(
                        &e.title,
                        format!(
                            "{} h    {}    {}   {}   {}",
                            e.tick,
                            match e.outcome.as_str() {
                                "selected" => "已采纳",
                                "applied" => "已执行",
                                "opened" => "已开启",
                                other => other,
                            },
                            e.source
                                .as_ref()
                                .and_then(|s| s.option.as_deref())
                                .unwrap_or(""),
                            effects(&e.effects),
                            e.event
                        ),
                    ));
                }
            }
        }
        _ => ai(h, &v, tab, &mut rows),
    }
    if rows.is_empty() {
        rows.push(Row::new(TABS[tab], "当前席位暂无可见记录"));
    }
    if v.next_tick >= v.end_tick || !v.authority.choices.is_empty() {
        for r in &mut rows {
            r.buttons
                .retain(|(_, o)| v.next_tick < v.end_tick && matches!(o, Order::Side(_)));
        }
    }
    rows
}
impl Board {
    pub(super) fn council_advance(&mut self) {
        if self.worker.is_some() {
            self.advance(24 - (self.view().tick % 24) as u32);
            return;
        }
        let g = &mut self.games[self.current];
        let before = g.view.tick;
        let mut msg = "已到次日";
        let result = g.host.auto_advance(24 - before % 24).and_then(|stop| {
            msg = match stop {
                AutoStop::ChooseSide => "请在内阁职务中选择政府",
                AutoStop::Event(_) => "请处理待决事件",
                AutoStop::Treaty(_) => "请处理条约谈判",
                AutoStop::Finished => "已到终局",
                AutoStop::Limit => "已到次日",
            };
            if self.autosave && g.host.view()?.tick / 24 != before / 24 {
                g.host.save(&g.save.with_extension("auto.json"))?;
            }
            Ok(())
        });
        self.refresh(result, msg);
        self.reset_army();
    }
    pub(super) fn check_council(&mut self, tab: usize) {
        assert!(self.office_input(&default(), Some(Vec2::new(957., 697.)), 0.));
        assert!(self.office.council);
        for i in 0..7 {
            self.office_click(Vec2::new(75. + 176. * i as f32, 90.));
            assert_eq!(self.office.tab, i);
            self.office_click(Vec2::new(65., FIRST));
            assert!(self.office.detail.is_some());
            self.leave_office();
        }
        if self.host().diplomacy().unwrap().is_some() {
            if tab != 1 {
                self.council_action(1, "互不侵犯");
                self.council_action(2, "提案");
                self.games[self.current].host.cycle();
                self.refresh(Ok(()), "");
                if tab == 6 {
                    self.council_action(2, "签署");
                }
            }
        } else if tab == 3 || tab == 4 {
            self.council_advance();
            if tab == 4 {
                self.council_action(3, "采纳");
            }
        } else if tab >= 5 {
            self.council_action(5, "委托");
            self.answer_probe_events();
            self.advance(1);
            assert!(self.host().ai().unwrap().active.is_some());
            if tab == 6 {
                self.council_action(5, "接管");
                self.advance(1);
                assert!(self.host().ai().unwrap().active.is_none());
            }
        }
        let state = (
            self.host().domestic().unwrap(),
            self.host().diplomacy().unwrap(),
            self.host().ai().unwrap(),
        );
        let game = &mut self.games[self.current];
        let checkpoint = game.save.with_extension("probe.json");
        game.host.save(&checkpoint).unwrap();
        game.host.load(&game.save).unwrap();
        game.host.load(&checkpoint).unwrap();
        self.refresh(Ok(()), "");
        assert_eq!(
            state,
            (
                self.host().domestic().unwrap(),
                self.host().diplomacy().unwrap(),
                self.host().ai().unwrap()
            )
        );
        self.office_tab(tab);
    }
    fn council_action(&mut self, tab: usize, label: &str) {
        self.office_tab(tab);
        let (i, j) = self
            .office
            .rows
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                r.buttons
                    .iter()
                    .position(|(l, _)| *l == label)
                    .map(|j| (i, j))
            })
            .expect(label);
        let before = self.view().tick;
        self.office.page = i / COUNT;
        self.office_click(Vec2::new(
            970. + 99. * j as f32,
            FIRST + 59. * (i % COUNT) as f32,
        ));
        self.advance(1);
        assert_eq!(self.view().tick, before + 1, "{}", self.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host(packs: &[&str]) -> MapHost {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let paths = packs.iter().map(|p| root.join(p)).collect::<Vec<_>>();
        MapHost::for_strategy(game_content::load_packs(&paths).unwrap()).unwrap()
    }
    fn order(h: &MapHost, tab: usize, label: &str) -> Order {
        records(h, tab)
            .into_iter()
            .flat_map(|r| r.buttons)
            .find(|(l, _)| *l == label)
            .expect(label)
            .1
    }
    fn apply(h: &mut MapHost, tab: usize, label: &str) {
        let cmd = order(h, tab, label);
        assert_eq!(h.govern(cmd).unwrap(), Decision::Applied);
    }
    #[test]
    fn private_draft_and_stale_signature() {
        let mut h = host(&["sample.joint", "sample.diplomacy"]);
        h.switch("demo:a").unwrap();
        apply(&mut h, 1, "互不侵犯");
        let send = order(&h, 2, "提案");
        h.switch("demo:b").unwrap();
        assert!(h.diplomacy().unwrap().unwrap().treaties.is_empty());
        assert_eq!(h.govern(send).unwrap(), Decision::Unauthorized);
        assert_eq!(h.view().unwrap().tick, 1);
        h.switch("demo:a").unwrap();
        apply(&mut h, 2, "提案");
        h.switch("demo:b").unwrap();
        assert!(matches!(h.auto_advance(24).unwrap(), AutoStop::Treaty(_)));
        let old = order(&h, 2, "签署");
        apply(&mut h, 2, "改中立");
        h.switch("demo:a").unwrap();
        assert_ne!(h.govern(old).unwrap(), Decision::Applied);
        assert_eq!(h.view().unwrap().tick, 3);
        apply(&mut h, 2, "签署");
        h.step(1).unwrap();
        let d = h.diplomacy().unwrap().unwrap();
        assert_eq!(d.treaties[0].status, Status::Superseded);
        assert_eq!(d.treaties[1].status, Status::Active);
        assert_eq!(d.treaties[1].terms.clauses, vec![Clause::Neutrality]);
        assert_eq!(d.treaties[1].signatures.len(), 2);
    }
    #[test]
    fn rejection_closes_negotiation() {
        let mut h = host(&["sample.joint", "sample.diplomacy"]);
        h.switch("demo:a").unwrap();
        apply(&mut h, 1, "结盟");
        apply(&mut h, 2, "提案");
        h.switch("demo:b").unwrap();
        apply(&mut h, 2, "拒绝");
        assert_eq!(
            h.diplomacy().unwrap().unwrap().treaties[0].status,
            Status::Rejected
        );
        assert!(records(&h, 2).iter().all(|r| r.buttons.is_empty()));
    }
    #[test]
    fn event_pause_and_receipt_are_private() {
        let mut h = host(&["ember.isles"]);
        h.switch("ember.isles:aurora").unwrap();
        assert!(matches!(h.auto_advance(24).unwrap(), AutoStop::Event(_)));
        let cmd = order(&h, 3, "采纳");
        h.switch("ember.isles:basalt").unwrap();
        assert_ne!(h.govern(cmd).unwrap(), Decision::Applied);
        assert_eq!(h.view().unwrap().tick, 1);
        h.switch("ember.isles:aurora").unwrap();
        apply(&mut h, 3, "采纳");
        assert!(records(&h, 4).iter().any(|r| r.text.contains("已采纳")));
        h.switch("ember.isles:basalt").unwrap();
        assert!(!records(&h, 4).iter().any(|r| r.title.contains("雾港")));
    }
    #[test]
    fn manual_takeover_and_history_follow_seat() {
        for label in ["委托", "授权"] {
            let mut h = host(&["base"]);
            h.switch("base:birch").unwrap();
            apply(&mut h, 5, label);
            assert!(h.ai().unwrap().pending.is_some());
            h.step(1).unwrap();
            assert!(h.ai().unwrap().active.is_some());
            h.switch("base:alder").unwrap();
            assert!(h.control_receipts().unwrap().is_empty());
            assert!(h.ai().unwrap().active.is_none());
            h.switch("base:birch").unwrap();
            apply(&mut h, 5, "接管");
            h.step(1).unwrap();
            let a = h.ai().unwrap();
            assert!(a.active.is_none() && a.plan.is_none() && a.pending.is_none());
            assert_eq!(h.control_receipts().unwrap().len(), 2);
            assert!(records(&h, 6)[0].text.contains("人工接管"));
        }
    }
    #[test]
    fn cabinet_uses_current_pack_and_seat() {
        let mut h = host(&["base", "sample.cabinet"]);
        h.switch("base:alder").unwrap();
        assert!(
            records(&h, 0)
                .iter()
                .any(|r| r.title == "经济工业" && r.text == "Alder Reformer")
        );
        h.switch("base:birch").unwrap();
        assert!(!records(&h, 0).iter().any(|r| r.text == "Alder Reformer"));
    }
}
