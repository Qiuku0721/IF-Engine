use super::*;
use game_session::map_view::{ArmyOrder, Force, Posture};

pub(super) fn works(h: &MapHost, v: &View, rows: &mut Vec<Row>) {
    let (Some(b), Some(r)) = (&v.relief, h.definitions().corridor()) else {
        return;
    };
    let a = &b.account;
    let left = r.work - a.local - a.foreign;
    let key = if b.sponsor { &r.source } else { &r.workshop };
    let site = h.region(key).unwrap();
    let bp = if b.sponsor {
        b.local_bp
    } else {
        b.partner_bp.unwrap_or_default()
    };
    let base = h
        .definitions()
        .scenario()
        .cells
        .iter()
        .find(|x| &x.region == key)
        .unwrap()
        .base_output;
    rows.push(
        Row::new(
            "道路工程",
            format!(
                "{} → {}    主建 {}  协作 {}  剩余 {} 点",
                r.source, r.destination, a.local, a.foreign, left
            ),
        )
        .action("定位工地", Order::Locate(key.clone())),
    );
    let state = if !b.safe {
        "控制中断，工程暂停"
    } else if b.cooperating {
        "协议生效，各自负担减产，退出保留进度"
    } else if b.sponsor {
        "独建中，可与对方签约分摊工期"
    } else {
        "未签约，本站维修暂不计入道路"
    };
    rows.push(
        Row::new("共建协议", format!("{}    {state}", r.workshop))
            .action("外交关系", Order::OpenDiplomacy),
    );
    rows.push(
        Row::new(
            "本地调配",
            format!(
                "{}  维修 {}%  基准日产 {base}  完工后请手动恢复生产",
                key,
                bp / 100
            ),
        )
        .action("恢复生产", Order::Repair(site, 0)),
    );
    if let Some(day) = a.completed {
        rows.push(Row::new(
            "道路已通",
            format!("第 {day} 天完工。指挥部后勤运输页可检查驻防、发运与签收。"),
        ));
        return;
    }
    let other = if !b.cooperating {
        0
    } else if b.sponsor {
        b.partner_bp.unwrap_or_default()
    } else {
        b.local_bp
    };
    for (label, rate) in [("投入三成", 3000u16), ("投入六成", 6000)] {
        let output = u128::from(base) * u128::from(10000 - rate) / 10000;
        let mut row = Row::new(
            label,
            format!(
                "本地基准日产 {output}  减产 {}  每天贡献 {rate} 点  按当前协作预计 {} 天完工",
                u128::from(base) - output,
                left.div_ceil(u64::from(rate) + u64::from(other))
            ),
        );
        if b.safe && (b.sponsor || b.cooperating) {
            row = row.action(label, Order::Repair(site, rate));
        } else {
            row.text = "暂停施工，先恢复控制或签署共建条约。".into();
        }
        rows.push(row);
    }
}

pub(super) fn supply(h: &MapHost, v: &MapView, rows: &mut Vec<Row>) {
    let Some(r) = h.definitions().corridor() else {
        return;
    };
    let Some(b) = h.domestic().unwrap().relief else {
        return;
    };
    let a = &b.account;
    let left = r.demand - a.delivered;
    // One day is needed for the last departure even with uninterrupted service.
    let days_left = (v.end - v.tick).div_ceil(24);
    let earliest = (r.demand - a.dispatched)
        .div_ceil(r.daily_capacity)
        .saturating_add(1);
    let status = if left == 0 {
        "全部签收"
    } else if !b.safe {
        "控制中断"
    } else if a.completed.is_none() {
        "道路未通"
    } else if !b.guarded {
        "缺少驻防"
    } else if a.dispatched == r.demand {
        "末批在途"
    } else if b.stock.is_some_and(|n| n <= r.reserve) {
        "库存不足"
    } else {
        "正常运输"
    };
    let warning = if left > 0 && earliest > days_left {
        "本局已来不及送齐"
    } else {
        ""
    };
    rows.push(
        Row::new(
            status,
            format!(
                "{} → {}  缺口 {left}  需求 {}  已签收 {}  {warning}",
                r.source, r.destination, r.demand, a.delivered
            ),
        )
        .action("发货仓", Order::Locate(r.source.clone()))
        .action("前哨", Order::Locate(r.destination.clone())),
    );
    rows.push(Row::new(
        "运输追踪",
        format!(
            "日运力 {}  车程 1 天  发出 {}  在途 {}  上日到货 {}",
            r.daily_capacity, a.dispatched, a.transit, a.last_arrival
        ),
    ));
    if let Some(n) = b.stock {
        rows.push(Row::new(
            "仓库余量",
            format!(
                "货源 {n}  保留 {}  前哨库存 {}  驻防中断时在途货物等待",
                r.reserve,
                b.destination_stock
                    .map_or_else(|| "不可见".to_owned(), |n| n.to_string())
            ),
        ));
    }
    rows.push(
        Row::new(
            "通路建设",
            format!(
                "主建 {}  协作 {}  总需 {}  {}",
                a.local,
                a.foreign,
                r.work,
                if b.cooperating {
                    "共建生效"
                } else {
                    "独建"
                }
            ),
        )
        .action("工程调配", Order::OpenWorks)
        .action("外交关系", Order::OpenDiplomacy),
    );
    if !b.sponsor {
        return;
    }
    let to = h.region(&r.destination).unwrap();
    for u in &v.army.as_ref().unwrap().units {
        if u.embarked || u.personnel == 0 {
            continue;
        }
        let force = Force::Unit(u.id);
        let row = if let Some(m) = &u.march {
            let Some(last) = m.legs.last() else { continue };
            Row::new(
                &u.name,
                format!(
                    "行军至 {}  第 {} 小时到达  到达后{}",
                    h.region_key(last.to),
                    last.arrive,
                    if m.garrison { "驻防" } else { "待命" }
                ),
            )
            .action("停止行军", Order::Army(ArmyOrder::Stop(u.id)))
        } else if u.position == to {
            let (label, p) = if u.posture == Posture::Garrison {
                ("解除驻防", Posture::Ready)
            } else {
                ("就地驻防", Posture::Garrison)
            };
            Row::new(
                &u.name,
                if b.guarded {
                    "驻防有效。撤走最后一支守军将暂停收发。"
                } else {
                    "到达前哨，须驻防才能保障车队。"
                },
            )
            .action(label, Order::Army(ArmyOrder::Post { force, posture: p }))
        } else if let Ok(m) = h.preview(force.clone(), to) {
            Row::new(
                &u.name,
                format!(
                    "{} → {}  第 {} 小时抵达并驻防，保障每日收发",
                    h.region_key(u.position),
                    r.destination,
                    m.legs.last().unwrap().arrive
                ),
            )
            .action(
                "进驻前哨",
                Order::Army(ArmyOrder::March {
                    force,
                    to,
                    garrison: true,
                }),
            )
        } else {
            Row::new(&u.name, "当前无法到达前哨，检查部队任务与通行权。")
        };
        rows.push(row);
    }
}

impl Board {
    // Drive the same row hit targets as the player, including page selection.
    fn relief_button(&mut self, label: &str) {
        let pending = self.host().pending();
        self.relief_click(label);
        if self.host().pending() > pending {
            self.advance(1);
            self.reload_office();
        }
    }
    fn relief_click(&mut self, label: &str) {
        let (i, j) = self
            .office
            .rows
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                r.buttons
                    .iter()
                    .position(|(name, _)| *name == label)
                    .map(|j| (i, j))
            })
            .unwrap_or_else(|| panic!("missing {label} at hour {}", self.view().tick));
        self.office.page = i / COUNT;
        self.office_click(Vec2::new(
            980. + 99. * j as f32,
            FIRST + 59. * (i % COUNT) as f32,
        ));
    }
    fn relief_switch(&mut self) {
        self.office = default();
        self.games[self.current].host.cycle();
        self.refresh(Ok(()), "换席");
        self.init_strategy();
    }
    pub(in crate::atlas) fn check_relief(&mut self, route: &str) {
        if route == "queue" || route == "resume" {
            if route == "queue" {
                self.office_tab(4);
                self.relief_click("投入三成");
                self.relief_click("投入六成");
                let site = self.host().region("earth:r_fra").unwrap();
                self.queue_order(Order::Repair(site, 10001), "越界校验");
                self.relief_switch();
                assert!(self.host().tickets().is_empty());
                self.relief_switch();
            }
            assert_eq!(self.view().tick, 0);
            assert_eq!(self.host().pending(), 3);
            assert!(self.host().tickets().iter().all(|t| t.receipt.is_none()));
            if route == "resume" {
                self.advance(1);
                assert_eq!(self.view().tick, 1);
                let results: Vec<_> = self
                    .host()
                    .tickets()
                    .iter()
                    .map(|t| t.receipt.unwrap().decision)
                    .collect();
                assert_eq!(
                    results,
                    [Decision::InvalidRatio, Decision::Applied, Decision::Applied]
                );
                assert_eq!(
                    self.host().domestic().unwrap().relief.unwrap().local_bp,
                    6000
                );
                self.advance(1);
                assert_eq!(self.host().tickets().len(), 3);
                assert_eq!(self.view().tick, 2);
            }
            self.save_key(KeyCode::F5);
            if route == "resume" {
                let settled = self.host().domestic().unwrap();
                self.autosave = true;
                self.advance(22);
                self.autosave = false;
                assert_eq!(self.view().tick, 24);
                self.save_key(KeyCode::F9);
                assert_eq!((self.view().tick, self.host().pending()), (2, 0));
                self.save_key(KeyCode::F6);
                assert_eq!(self.view().tick, 24);
                self.save_key(KeyCode::F8);
                assert_eq!((self.view().tick, self.host().pending()), (0, 3));
                self.advance(2);
                assert_eq!(self.host().tickets().len(), 3);
                assert_eq!(self.host().domestic().unwrap(), settled);
            }
            let game = &self.games[self.current];
            eprintln!(
                "clock {route} tick={} pending={} tickets={:?}",
                game.view.tick,
                game.host.pending(),
                game.host.tickets()
            );
            self.office_tab(6);
            return;
        }
        self.office.command = true;
        self.office_tab(5);
        self.relief_button("发货仓");
        assert_eq!(self.key(self.selected), Some("earth:r_fra"));
        self.office.command = true;
        self.office_tab(5);
        if route == "supply" {
            return;
        }
        self.relief_button("进驻前哨");
        self.relief_button("工程调配");
        if route == "works" {
            return;
        }
        let joint = route != "solo";
        self.relief_button(if joint {
            "投入三成"
        } else {
            "投入六成"
        });
        if joint {
            self.relief_button("外交关系");
            self.relief_button("联合修路");
            self.office_tab(2);
            self.relief_button("提案");
            self.relief_switch();
            self.office.council = true;
            self.office_tab(2);
            if route == "treaty" {
                return;
            }
            self.relief_button("签署");
            self.advance(1);
            self.office = default();
            self.office_tab(4);
            self.relief_button("投入三成");
            self.relief_switch();
        }
        self.advance(144 - self.view().tick as u32);
        self.office = default();
        self.office_tab(4);
        self.relief_button("恢复生产");
        if joint {
            self.relief_switch();
            self.office_tab(4);
            self.relief_button("恢复生产");
            self.relief_switch();
        }
        self.office = default();
        if route == "transit" {
            self.advance(192 - self.view().tick as u32);
            self.office.command = true;
            self.office_tab(5);
            return;
        }
        self.advance(336 - self.view().tick as u32);
        let b = self.host().domestic().unwrap().relief.unwrap();
        assert_eq!(b.account.delivered, 640);
        assert_eq!(b.stock, Some(if joint { 681 } else { 501 }));
        eprintln!("relief {route} {b:?}");
        let game = &self.games[self.current];
        game.host.save(&game.save).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    fn host() -> MapHost {
        static C: OnceLock<game_content::Validated> = OnceLock::new();
        MapHost::new(
            C.get_or_init(|| {
                game_content::load_packs(&[
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.relief")
                ])
                .unwrap()
            })
            .clone(),
        )
        .unwrap()
    }
    fn button(h: &MapHost, label: &str) -> Order {
        let rows = match label {
            "投入三成" | "投入六成" | "恢复生产" => records(h, 4),
            "联合修路" => council::records(h, 1),
            "提案" | "签署" | "仅共建" | "退出" | "拒绝" => council::records(h, 2),
            _ => command::records(h, &h.view().unwrap(), 5),
        };
        rows.into_iter()
            .flat_map(|r| r.buttons)
            .find(|(k, _)| *k == label)
            .unwrap_or_else(|| panic!("missing {label} at {}", h.view().unwrap().tick))
            .1
    }
    fn click(h: &mut MapHost, label: &str) {
        let order = button(h, label);
        assert_eq!(h.govern(order).unwrap(), Decision::Applied, "{label}");
    }
    #[test]
    fn local_clock_replays_joint_map_buttons_with_explicit_steps() {
        use game_protocol::Command;
        use game_session::room::LocalClock;
        let mut h = host();
        let c = h.definitions().clone();
        let north = "tide:north";
        let south = "tide:south";
        let mut clock = LocalClock::new(c.clone(), vec![north.into(), south.into()], None).unwrap();
        use game_session::map_view::{MapJob, MapWorker};
        let mut display = MapHost::open_campaign(c.clone(), north, None).unwrap();
        let worker_save =
            std::env::temp_dir().join(format!("if-clock-worker-{}.json", std::process::id()));
        let mut worker = MapWorker::start(&mut display, worker_save.clone(), false).unwrap();
        let mut run = |job: MapJob| {
            worker.send(&display, job).unwrap();
            let start = std::time::Instant::now();
            loop {
                if let Some(reply) = worker.poll().unwrap() {
                    reply.result.unwrap();
                    if let Some((host, view)) = reply.snapshot {
                        assert_eq!(host.view().unwrap(), view);
                        display = host;
                    }
                    break display.domestic().unwrap();
                }
                assert!(start.elapsed().as_secs() < 30);
                std::thread::yield_now();
            }
        };
        let mut showing = north;
        let mut count = 0;
        for tick in 0..336 {
            let action = match tick {
                0 => Some((north, "进驻前哨")),
                1 => Some((north, "投入三成")),
                2 => Some((north, "联合修路")),
                3 => Some((north, "提案")),
                4 => Some((south, "签署")),
                6 => Some((south, "投入三成")),
                144 => Some((north, "恢复生产")),
                145 => Some((south, "恢复生产")),
                _ => None,
            };
            if let Some((country, label)) = action {
                h.switch(country).unwrap();
                clock.switch(country).unwrap();
                let order = button(&h, label);
                if showing != country {
                    run(MapJob::Cycle);
                    showing = country;
                }
                let pending = run(MapJob::Order(Box::new(order.clone()), label.into()));
                assert_eq!(pending.next_tick, tick);
                let cmd = clock.prepare(order.clone()).unwrap();
                let ticket = clock.command(cmd, tick).unwrap().unwrap();
                assert_eq!(clock.view().unwrap().next_tick, tick);
                assert!(ticket.receipt.is_none());
                assert_eq!(h.govern(order).unwrap(), Decision::Applied);
                count += 1;
            } else {
                h.step(1).unwrap();
            }
            clock.command(Command::Step, tick).unwrap();
            let result = run(MapJob::Advance(1));
            if tick == 167 {
                clock =
                    LocalClock::restore(c.clone(), south, &clock.checkpoint().unwrap()).unwrap();
            }
            if action.is_some() || tick % 24 == 23 {
                assert_eq!(clock.view().unwrap(), h.domestic().unwrap());
                assert_eq!(result, h.domestic().unwrap());
            }
        }
        assert_eq!(count, 8);
        clock.switch(north).unwrap();
        assert_eq!(clock.view().unwrap().relief.unwrap().account.delivered, 640);
        let file = std::env::temp_dir().join(format!("if-clock-{}.json", std::process::id()));
        h.save(&file).unwrap();
        let old = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(clock.export_world().unwrap(), old);
        run(MapJob::Save);
        assert_eq!(std::fs::read_to_string(&worker_save).unwrap(), old);
        std::fs::remove_file(worker_save).unwrap();
    }
    fn day(h: &mut MapHost, d: u32) {
        h.step(d * 24 - h.view().unwrap().tick as u32).unwrap();
    }
    fn start(joint: bool) -> MapHost {
        let mut h = host();
        h.switch("tide:north").unwrap();
        click(&mut h, "进驻前哨");
        click(
            &mut h,
            if joint {
                "投入三成"
            } else {
                "投入六成"
            },
        );
        if joint {
            click(&mut h, "联合修路");
            click(&mut h, "提案");
            h.cycle();
            click(&mut h, "签署");
            h.step(1).unwrap();
            assert!(h.domestic().unwrap().relief.unwrap().cooperating);
            click(&mut h, "投入三成");
            h.cycle();
        }
        h
    }
    #[test]
    fn direct_and_joint_charge_separate_warehouses_and_resume() {
        for joint in [false, true] {
            let mut h = start(joint);
            day(&mut h, 6);
            let b = h.domestic().unwrap().relief.unwrap();
            assert!(b.guarded);
            assert_eq!(b.account.completed, Some(6));
            assert_eq!(b.account.foreign, if joint { 18000 } else { 0 });
            assert_eq!(b.account.transit, 80);
            click(&mut h, "恢复生产");
            if joint {
                h.cycle();
                click(&mut h, "恢复生产");
                h.cycle();
            }
            let dir = std::env::temp_dir().join(format!("if-road-{}-{joint}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("day6.json");
            h.save(&file).unwrap();
            let mut restored = host();
            restored.load(&file).unwrap();
            day(&mut h, 14);
            day(&mut restored, 14);
            assert_eq!(h.domestic().unwrap(), restored.domestic().unwrap());
            let b = h.domestic().unwrap().relief.unwrap();
            assert_eq!(b.account.delivered, 640);
            assert_eq!(b.destination_stock, Some(640));
            assert_eq!(b.stock, Some(if joint { 681 } else { 501 }));
            h.cycle();
            assert_eq!(
                h.view().unwrap().regions["earth:r_deu"].stock,
                Some(if joint { 1321 } else { 1501 })
            );
            std::fs::remove_file(file).unwrap();
        }
    }
    #[test]
    fn exit_keeps_work_and_releasing_the_guard_holds_cargo() {
        let mut h = start(true);
        day(&mut h, 3);
        h.cycle();
        click(&mut h, "退出");
        h.cycle();
        day(&mut h, 9);
        let b = h.domestic().unwrap().relief.unwrap();
        assert_eq!(b.account.foreign, 9000);
        assert_eq!(b.account.completed, Some(9));
        assert_eq!(b.account.transit, 80);
        click(&mut h, "解除驻防");
        day(&mut h, 10);
        let a = h.domestic().unwrap().relief.unwrap().account;
        assert_eq!((a.delivered, a.transit, a.dispatched), (0, 80, 80));
        click(&mut h, "就地驻防");
        day(&mut h, 14);
        let a = h.domestic().unwrap().relief.unwrap().account;
        assert_eq!((a.delivered, a.transit, a.dispatched), (320, 80, 400));
    }
    #[test]
    fn rejected_offer_and_cancelled_march_leave_the_road_unsupplied() {
        let mut h = host();
        click(&mut h, "进驻前哨");
        click(&mut h, "停止行军");
        click(&mut h, "投入六成");
        click(&mut h, "联合修路");
        click(&mut h, "提案");
        h.cycle();
        click(&mut h, "拒绝");
        assert!(h.domestic().unwrap().relief.unwrap().stock.is_none());
        // Unilateral local repairs are never credited to a rejected joint project.
        h.repair("earth:r_deu", 6000).unwrap();
        day(&mut h, 7);
        h.cycle();
        let b = h.domestic().unwrap().relief.unwrap();
        assert_eq!(b.account.completed, Some(6));
        assert_eq!((b.account.foreign, b.account.dispatched), (0, 0));
        let rows = command::records(&h, &h.view().unwrap(), 5);
        assert_eq!(rows[0].title, "缺少驻防");
        assert!(rows[0].text.contains("来不及"));
    }
    #[test]
    fn counteroffer_removes_passage_and_requires_new_signature() {
        let mut h = host();
        click(&mut h, "联合修路");
        click(&mut h, "提案");
        h.cycle();
        click(&mut h, "仅共建");
        assert!(!h.domestic().unwrap().relief.unwrap().cooperating);
        h.cycle();
        click(&mut h, "签署");
        h.step(1).unwrap();
        assert!(h.domestic().unwrap().relief.unwrap().cooperating);
        assert_eq!(
            h.diplomacy().unwrap().unwrap().treaties[1].terms.clauses,
            vec![game_session::map_view::Clause::JointWorks]
        );
    }
}
