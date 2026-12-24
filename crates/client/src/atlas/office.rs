use super::*;
use game_session::{
    Decision, EngineeringOrder as Works, PeopleOrder, ProjectStage, View,
    map_view::{StrategyOrder as Order, TechOrder},
};
mod command;
mod council;
mod relief;
const TABS: [&str; 7] = [
    "政治与议案",
    "财政预算",
    "人口就业",
    "工业生产",
    "建筑工程",
    "科技研究",
    "修正来源",
];
const COUNT: usize = 6;
const TOP: f32 = 252.;
const FIRST: f32 = TOP + 26.;

const BRASS: u32 = 0xb28b52;

#[derive(Default)]
pub(super) struct Office {
    pub active: bool,
    command: bool,
    council: bool,
    tab: usize,
    page: usize,
    rows: Vec<Row>,
    detail: Option<usize>,
    illustration: Option<String>,
    subject: String,
    icons: Vec<Handle<Image>>,
}
struct Row {
    title: String,
    text: String,
    image: Option<String>,
    buttons: Vec<(&'static str, Order)>,
}
impl Row {
    fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            image: None,
            buttons: vec![],
        }
    }
    fn illustrated(mut self, key: &str) -> Self {
        self.image = Some(key.to_owned());
        self
    }
    fn action(mut self, name: &'static str, order: Order) -> Self {
        self.buttons.push((name, order));
        self
    }
}
fn priority(first: bool) -> &'static str {
    if first { "优先" } else { "后置" }
}
fn cap(n: Option<u64>) -> String {
    n.map_or_else(|| "无限制".into(), |x| x.to_string())
}
fn effects(items: &[game_content::RuleEffect]) -> String {
    use game_content::RuleEffect::*;
    items
        .iter()
        .map(|e| match e {
            Invoke { key } => format!("调用 {key}"),
            AddState { key, region, delta } => format!("{region} {key} {delta:+}"),
            SetState { key, region, value } => format!("{region} {key} 设为 {value}"),
            Variable { key, delta } => format!("{key} {delta:+}"),
            Resource {
                region,
                resource,
                delta,
            } => format!("{region} {resource} {delta:+}"),
            Cash { region, delta } => format!("{region} 资金 {delta:+}"),
            Production {
                region,
                resource,
                basis_points,
                days,
                cap: limit,
            } => format!(
                "{region} {resource} {basis_points:+} bp，持续 {days} 天，上限 {}",
                cap(*limit)
            ),
            RepairRatio {
                region,
                basis_points,
            } => format!("{region} 修复比例 {basis_points} bp"),
            Project { project, action } => format!("工程 {project} {action:?}"),
            Schedule { event, hours } => format!("{hours} 小时后触发 {event}"),
            SupportTransfer {
                region,
                from,
                to,
                amount,
                ..
            } => format!(
                "{region} 支持转移 {} → {}  {amount}",
                from.as_deref().unwrap_or("无党派"),
                to.as_deref().unwrap_or("无党派")
            ),
            Law {
                group,
                level,
                duration_days,
            } => format!("法律 {group:?} 等级 {level} 期限 {duration_days} 天"),
            RenewLaw {
                group,
                duration_days,
            } => format!("法律 {group:?} 续期 {duration_days} 天"),
            Appoint { role, person } => format!("任命 {person} 担任 {role:?}"),
        })
        .collect::<Vec<_>>()
        .join("  /  ")
}
fn governments(v: &View, rows: &mut Vec<Row>) {
    let g = &v.authority;
    for (i, id) in g.choices.iter().enumerate() {
        rows.push(
            Row::new(
                "选择政府",
                format!("席位 {}   第 {} 代", id.slot, id.generation),
            )
            .action("加入", Order::Side(i)),
        );
    }
    for w in &g.warnings {
        rows.push(Row::new("政府通报", w));
    }
}
fn agenda(v: &View, rows: &mut Vec<Row>) {
    if let Some(events) = &v.events {
        for e in &events.pending {
            for o in &e.options {
                let mut row = Row::new(
                    &e.title,
                    format!(
                        "{}   截止 {} h   {}   {}",
                        o.title,
                        e.expires,
                        o.reason.as_deref().unwrap_or(""),
                        effects(&o.effects)
                    ),
                );
                // Namespace-independent event art. Other packs can reuse the same subject.
                row.image = Some(
                    match e.key.rsplit(':').next() {
                        Some("drought" | "water_supply") => "water_supply",
                        Some("stores" | "grain_depot") => "grain_depot",
                        _ => "council",
                    }
                    .to_owned(),
                );
                if o.available {
                    row = row.action("采纳", Order::Event(e.instance, o.index));
                }
                rows.push(row);
            }
        }
    }
}
fn cabinet(host: &MapHost, v: &View, rows: &mut Vec<Row>) {
    let definitions = host.definitions().extensions().politics.as_ref();
    let g = &v.authority;
    for a in &g.cabinet {
        rows.push(Row::new(
            match a.role {
                game_content::CabinetRole::GovernmentCoordination => "政府协调",
                game_content::CabinetRole::EconomyIndustry => "经济工业",
                game_content::CabinetRole::ForeignAffairs => "外交",
                game_content::CabinetRole::Military => "军事",
            },
            a.person.as_deref().map_or("空缺", |k| {
                definitions
                    .and_then(|d| d.persons.iter().find(|p| p.id == k))
                    .map_or(k, |p| p.name.as_str())
            }),
        ));
    }
}
fn politics(host: &MapHost, v: &View, rows: &mut Vec<Row>) {
    let definitions = host.definitions().extensions().politics.as_ref();
    let support = |shares: &std::collections::BTreeMap<String, u32>, other: u32| {
        let mut list = vec![format!("无党派 {:.2}%", other as f64 / 10000.)];
        for (k, n) in shares {
            let name = definitions
                .and_then(|d| d.parties.iter().find(|p| &p.id == k))
                .map_or(k, |p| &p.name);
            list.push(format!("{name} {:.2}%", *n as f64 / 10000.));
        }
        list.join("   ")
    };
    let g = &v.authority;
    governments(v, rows);
    agenda(v, rows);
    rows.push(Row::new(
        format!("第 {} 代政府", g.generation),
        format!(
            "可用资金 {}    辖区 {}    待决议案 {}",
            g.available,
            v.regions
                .iter()
                .filter(|r| r.controller == v.government)
                .count(),
            v.events.as_ref().map_or(0, |e| e.pending.len())
        ),
    ));
    for law in &g.laws {
        rows.push(Row::new(
            &law.title,
            format!(
                "{}   第 {} 日生效   到期 {}   {}",
                law.levels[law.level as usize],
                law.since_day,
                law.expires_day.map_or("长期".into(), |d| d.to_string()),
                if law.renewal_due { "待续期" } else { "" }
            ),
        ));
    }
    cabinet(host, v, rows);
    for i in &g.interest_groups {
        rows.push(Row::new(
            &i.name,
            format!("不满 {}    组织度 {}", i.grievance, i.organization),
        ));
    }
    if let Some(p) = &g.national_support {
        rows.push(Row::new(
            "全国支持度",
            format!(
                "成人 {}    {}",
                p.adult_population,
                support(&p.shares, p.unaffiliated)
            ),
        ));
    }
    for r in &v.regions {
        if let Some(p) = &r.political_support {
            rows.push(Row::new(&r.name, support(&p.shares, p.unaffiliated)));
        }
    }
    if let Some(events) = &v.events {
        for e in events.recent.iter().rev() {
            rows.push(Row::new(
                &e.title,
                format!(
                    "{} h   {}   {}   {}",
                    e.tick,
                    e.outcome,
                    effects(&e.effects),
                    e.source.as_ref().map_or_else(
                        || e.event.clone(),
                        |s| format!(
                            "{} / {} / {}   {}",
                            s.pack,
                            s.file.as_deref().unwrap_or(""),
                            s.option.as_deref().unwrap_or(""),
                            s.paths
                                .iter()
                                .map(|p| p.join(" → "))
                                .collect::<Vec<_>>()
                                .join(" / ")
                        )
                    )
                ),
            ));
        }
    }
}
fn budget(v: &View, rows: &mut Vec<Row>) {
    rows.push(Row::new(
        "国库",
        format!(
            "当前可用 {}    收支明细以最近一次日结为准",
            v.authority.available
        ),
    ));
    if let Some(p) = v.policy {
        rows.push(
            Row::new(
                "生产限额",
                format!(
                    "上限 {}    研究{}",
                    p.production_limit,
                    priority(p.research_first)
                ),
            )
            .action(
                "减 10",
                Order::Budget(game_session::Policy {
                    production_limit: p.production_limit.saturating_sub(10),
                    ..p
                }),
            )
            .action(
                "加 10",
                Order::Budget(game_session::Policy {
                    production_limit: p.production_limit.saturating_add(10),
                    ..p
                }),
            )
            .action(
                "切优先",
                Order::Budget(game_session::Policy {
                    research_first: !p.research_first,
                    ..p
                }),
            ),
        );
    } else {
        rows.push(Row::new("预算", "当前席位没有可调整的预算"));
    }
    if let Some(f) = &v.fiscal {
        rows.push(Row::new(
            format!("第 {} 日收支", f.day),
            format!(
                "期初 {}   期末 {}   净变动 {:+}   未付 {}",
                f.opening,
                f.closing,
                i128::from(f.closing) - i128::from(f.opening),
                f.unpaid
            ),
        ));
        rows.push(Row::new(
            "收入与转账",
            format!(
                "收入 {}   收款 {}   支付 {}   规则 +{} / -{}",
                f.income, f.received, f.paid, f.rule_added, f.rule_removed
            ),
        ));
        rows.push(Row::new(
            "支出明细",
            format!(
                "服务 {}   维护 {}   生产 {}   工程 {}   科研 {}   欠款 {:?}",
                f.service, f.upkeep, f.production, f.engineering, f.research, f.arrears
            ),
        ));
        rows.push(Row::new(
            "资金占用",
            format!(
                "锁定 {}    预留 {}    释放 {}",
                f.locked, f.reserved, f.released
            ),
        ));
    } else {
        rows.push(Row::new("最近日结", "暂无财政日报"));
    }
    for h in &v.authority.holdings {
        rows.push(Row::new(
            &h.contract,
            format!("托管 {}   在途 {}", h.escrow, h.in_transit),
        ));
    }
}
fn people(v: &View, rows: &mut Vec<Row>) {
    for r in &v.regions {
        if let Some(p) = &r.population {
            let mut sectors = p.priority;
            sectors.rotate_left(1);
            let names = p
                .priority
                .map(|i| ["农业", "工业", "运输", "行政"][i as usize])
                .join(" → ");
            rows.push(Row::new(
                &r.name,
                format!(
                    "年龄组 {:?}   待业 {}   服役 {}   可征 {}   适应中 {}",
                    p.ages, p.unemployed, p.serving, p.eligible, p.adapting
                ),
            ));
            rows.push(
                Row::new(
                    "岗位顺序",
                    format!("{names}    农工运行就业 {:?}", p.employed),
                )
                .action(
                    "轮换",
                    Order::People(PeopleOrder::Priority {
                        region: r.id,
                        sectors,
                    }),
                ),
            );
            for (key, n) in &p.needs {
                rows.push(Row::new(
                    key,
                    format!(
                        "需求 {}   消耗 {}   缺口 {}   库存 {} 天   满足 {:.2}%",
                        n.demand,
                        n.consumed,
                        n.unmet,
                        n.stock_days,
                        n.satisfaction_bp as f32 / 100.
                    ),
                ));
            }
        } else if let Some(n) = r.adults {
            rows.push(Row::new(&r.name, format!("成年人口 {n}")));
        }
    }
    if v.regions.iter().any(|r| r.population.is_some()) {
        for u in &v.authority.units {
            let mut row = Row::new(
                &u.key,
                format!("人员 {}   装备 {}", u.personnel, u.equipment),
            )
            .action(
                "征 1",
                Order::People(PeopleOrder::Recruit {
                    unit: u.id,
                    count: 1,
                }),
            );
            if u.personnel > 0 {
                row = row.action(
                    "退 1",
                    Order::People(PeopleOrder::Demobilize {
                        unit: u.id,
                        count: 1,
                    }),
                );
            }
            rows.push(row);
        }
    }
}
fn industry(host: &MapHost, v: &View, rows: &mut Vec<Row>) {
    let ext = host.definitions().extensions();
    for r in &v.regions {
        if let Some(s) = &r.industry {
            rows.push(
                Row::new(
                    &r.name,
                    format!(
                        "{} 库存 {}   上次产出 {}   修复 {:.2}%   维修点 {}",
                        v.primary,
                        s.stock,
                        s.last_output.map_or("—".into(), |n| n.to_string()),
                        s.repair_bp as f32 / 100.,
                        s.repair_points
                    ),
                )
                .action(
                    "减 10%",
                    Order::Repair(r.id, s.repair_bp.saturating_sub(1000)),
                )
                .action(
                    "加 10%",
                    Order::Repair(r.id, (s.repair_bp + 1000).min(10000)),
                ),
            );
            for (k, n) in &s.other_stocks {
                rows.push(Row::new(k, format!("{}   库存 {n}", r.name)));
            }
        }
        if let Some(f) = &r.facility {
            rows.push(
                Row::new(
                    "设施",
                    format!(
                        "可用机器 {} / {}    岗位 {}    电力 {}    损伤 {:?}",
                        f.available, f.machines, f.jobs, f.power, f.damage
                    ),
                )
                .action(
                    if f.disabled { "启用" } else { "停用" },
                    Order::Works(Works::Disable {
                        region: r.id,
                        disabled: !f.disabled,
                    }),
                ),
            );
        }
        if r.controller == v.government
            && let Some(e) = &ext.economy
        {
            for l in &e.lines {
                let actual = v
                    .engineering
                    .as_ref()
                    .and_then(|w| w.lines.iter().find(|a| a.key == l.id));
                if !actual.map_or(l.region == r.name, |a| a.region == r.id) {
                    continue;
                }
                let key = actual.map_or(&l.recipe, |a| &a.recipe);
                if let Some(recipe) = e.recipes.iter().find(|a| a.id == *key) {
                    let state = actual.map_or(String::new(), |a| {
                        format!(
                            "熟练 {} bp {}",
                            a.proficiency_bp,
                            if a.stopped { "停产" } else { "运行" }
                        )
                    });
                    rows.push(Row::new(
                        &l.id,
                        format!(
                            "{} × {}   单批成本 {}   计划 {} 批   {state}   配方 {key}   投入 {:?}",
                            recipe.output, recipe.quantity, recipe.cost, l.batches, recipe.inputs
                        ),
                    ));
                }
            }
        }
        if let Some(d) = &r.daily {
            for l in &d.lines {
                rows.push(Row::new(
                    &l.id,
                    format!(
                        "第 {} 日   完成 {} / {} 批   支出 {}   {}",
                        d.day,
                        l.batches,
                        l.requested,
                        l.spent,
                        l.constraint.as_deref().unwrap_or("")
                    ),
                ));
            }
            for (k, f) in &d.flows {
                rows.push(Row::new(
                    k,
                    format!(
                        "期初 {}   产出 {}   投入 {}   消耗 {}   维护 {}   发货 {}   缺口 {}",
                        f.opening,
                        f.produced,
                        f.inputs,
                        f.consumed,
                        f.maintenance,
                        f.shipped,
                        f.unmet
                    ),
                ));
            }
        }
    }
}
fn building(host: &MapHost, v: &View, rows: &mut Vec<Row>) {
    relief::works(host, v, rows);
    let Some(w) = &v.engineering else { return };
    let p = w.policy;
    rows.push(
        Row::new(
            "工程预算",
            format!(
                "限额 {}    工程{}    结余 {} 分",
                p.limit,
                priority(p.first),
                w.credit_centi
            ),
        )
        .action(
            "减 10",
            Order::Works(Works::Budget(game_session::EngineeringBudget {
                limit: p.limit.saturating_sub(10),
                ..p
            })),
        )
        .action(
            "加 10",
            Order::Works(Works::Budget(game_session::EngineeringBudget {
                limit: p.limit.saturating_add(10),
                ..p
            })),
        )
        .action(
            "切优先",
            Order::Works(Works::Budget(game_session::EngineeringBudget {
                first: !p.first,
                ..p
            })),
        ),
    );
    for t in &w.projects {
        let project = t.id;
        let stage = match t.stage {
            ProjectStage::Queued => "待开工",
            ProjectStage::Work => "施工",
            ProjectStage::Dismantle => "拆卸",
            ProjectStage::Transit => "运输",
            ProjectStage::Install => "安装",
            ProjectStage::Done => "完成",
            ProjectStage::Cancelled => "取消",
        };
        let mut row = Row::new(
            &t.key,
            format!(
                "{}   {stage} {} / {}   优先级 {}   {}   待付 {} 分   已付 {} 分   备料 {:?}   {:?}",
                host.region_key(t.region),
                t.progress,
                t.required,
                t.priority,
                t.blocked.as_deref().unwrap_or(""),
                t.remaining_cash_centi,
                t.spent_centi,
                t.materials_centi,
                t.refit
            ),
        );
        let open = !matches!(t.stage, ProjectStage::Done | ProjectStage::Cancelled)
            && v.regions
                .iter()
                .any(|r| r.id == t.region && r.controller == v.government);
        if open {
            row = if t.stage == ProjectStage::Queued {
                row.action("开工", Order::Works(Works::Start(project)))
            } else {
                row.action(
                    if t.paused { "继续" } else { "暂停" },
                    Order::Works(Works::Pause {
                        project,
                        paused: !t.paused,
                    }),
                )
            };
            row = row
                .action(
                    "提级",
                    Order::Works(Works::Priority {
                        project,
                        priority: t.priority.saturating_add(1),
                    }),
                )
                .action("取消", Order::Works(Works::Cancel(project)));
        }
        rows.push(row);
        if let Some(def) = &host.definitions().extensions().engineering {
            let cfg = &def.projects[project.0 as usize];
            if open {
                for key in cfg.materials_centi_per_work.keys() {
                    if let Some(resource) = host
                        .definitions()
                        .scenario()
                        .resources
                        .iter()
                        .position(|k| k == key)
                    {
                        let held = t.materials_centi.get(key).copied().unwrap_or(0);
                        rows.push(
                            Row::new(
                                key,
                                format!("工程备料 {}.{:02} 单位", held / 100, held % 100),
                            )
                            .action(
                                "拨入 1",
                                Order::Works(Works::Stock {
                                    project,
                                    resource: resource as u32,
                                    quantity: 1,
                                }),
                            ),
                        );
                    }
                }
            }
            rows.push(Row::new(
                "工程效果",
                format!(
                    "{:?}    单位用料（百分之一） {:?}",
                    cfg.effect, cfg.materials_centi_per_work
                ),
            ));
        }
    }
}
fn research_state(reason: Option<&str>) -> &str {
    match reason {
        Some("completed") => "已完成",
        Some("paused") => "已暂停",
        Some("prerequisite") => "缺前置",
        Some("industry") => "机器不足",
        Some("ahead limit") => "超前受限",
        Some("no active institute") => "研究所未运行",
        Some("budget paused") => "预算暂停",
        Some("not scheduled") => "未安排",
        Some(other) => other,
        None => "研究中",
    }
}
fn allocations(shares: [u16; 6]) -> String {
    ["工业", "后勤", "陆军", "海军", "航空", "民用"]
        .into_iter()
        .zip(shares)
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| format!("{k} {}%", f32::from(n) / 100.))
        .collect::<Vec<_>>()
        .join("  ")
}
fn research(host: &MapHost, rows: &mut Vec<Row>) {
    let Some(book) = host.definitions().technology() else {
        return;
    };
    let Ok(Some(t)) = host.technology() else {
        return;
    };
    let p = &t.program;
    let mut row = Row::new(
        "科研计划",
        format!(
            "累计投入 {}   队列 {}   当前分配 {}",
            p.invested,
            p.queue.as_ref().map_or("自动".into(), |q| q.join(" → ")),
            p.plan.as_ref().map_or("未设定".into(), |a| format!(
                "预算 {}   {}",
                a.budget,
                allocations(a.shares)
            ))
        ),
    );
    if p.queue.is_some() {
        row = row.action("自动", Order::Research(TechOrder::Queue(None)));
    }
    rows.push(row);
    for (k, plan) in &book.presets {
        rows.push(
            Row::new(
                match k.as_str() {
                    "army" => "陆军优先",
                    "balanced" => "均衡研究",
                    "factory" => "工业优先",
                    _ => k.as_str(),
                },
                format!(
                    "预算 {}   {}   提前 {} 天",
                    plan.budget,
                    allocations(plan.shares),
                    plan.ahead_days
                ),
            )
            .illustrated(match k.as_str() {
                "army" => "army",
                "factory" => "industry",
                _ => "balance",
            })
            .action("应用", Order::Research(TechOrder::Preset(k.clone()))),
        );
    }
    for d in p.week.iter().rev().take(1) {
        rows.push(Row::new(
            format!("第 {} 日科研", d.day),
            format!(
                "能力 {}   花费 {}   {}   分配 {:?}   完成 {:?}",
                d.capacity,
                d.spent,
                d.reason.as_deref().unwrap_or(""),
                d.allocated,
                d.completed
            ),
        ));
    }
    for (a, n) in t.candidates.iter().zip(&book.projects) {
        let id = &a.project;
        let paused = p.paused.contains(id);
        let mut row = Row::new(
            &n.name,
            format!(
                "剩余 {} / {}    {}   前置 {}   {}   {id}   {}   基础成本 {}   可用日 {}   最少机器 {}   产出 {:?} +{} bp",
                a.remaining,
                a.cost,
                research_state(a.blocked.as_deref()),
                if n.requires.is_empty() {
                    "无".into()
                } else {
                    n.requires.join(" + ")
                },
                a.estimate_days
                    .map_or(String::new(), |d| format!("约 {d} 天")),
                n.explanation,
                n.cost,
                n.available_day,
                n.min_machines,
                n.output,
                n.bonus_bp
            ),
        );
        let symbol = id.rsplit(':').next().unwrap_or_default();
        row.image = Some(
            if art::bytes(symbol).is_some_and(|b| b[16..20] == 80u32.to_be_bytes()) {
                symbol
            } else {
                "industrial_methods"
            }
            .to_owned(),
        );
        if a.remaining > 0 {
            let mut q = p.queue.clone().unwrap_or_default();
            let remove = q.contains(id);
            if remove {
                q.retain(|k| k != id);
            } else {
                q.push(id.clone());
            }
            row = row
                .action(
                    if remove { "出队" } else { "入队" },
                    Order::Research(TechOrder::Queue((!q.is_empty()).then_some(q))),
                )
                .action(
                    if paused { "继续" } else { "暂停" },
                    Order::Research(TechOrder::Pause {
                        project: id.clone(),
                        paused: !paused,
                    }),
                );
        }
        rows.push(row);
    }
    for i in &book.institutes {
        rows.push(Row::new(
            "研究所定义",
            format!("{}   人员 {}   能力 {}", i.region, i.staff, i.capacity),
        ));
    }
    for n in t.notices {
        rows.push(Row::new("研究通报", n));
    }
}
fn sources(host: &MapHost, v: &View, rows: &mut Vec<Row>) {
    let day = v.next_tick / 24;
    for m in &host.definitions().scenario().modifiers {
        let d = &m.when.campaign_day;
        if (u64::from(d.min)..=u64::from(d.max)).contains(&day) {
            rows.push(Row::new(
                &m.id,
                format!(
                    "{}   {}   {:+} bp   起算日 {} 至 {}（从 0 起）",
                    m.target.resource, m.modifier.field, m.modifier.add_basis_points, d.min, d.max
                ),
            ));
        }
    }
    for r in &v.regions {
        for (k, b, c) in &r.local_modifiers {
            rows.push(Row::new(
                k,
                format!("{}   地区修正 {b:+} bp   上限 {}", r.name, cap(*c)),
            ));
        }
        if let Some(d) = &r.daily {
            for (k, f) in &d.flows {
                if let Some(o) = &f.rule_output {
                    rows.push(Row::new(k,format!("{}   第 {} 日   未封顶 {} → 实产 {}   事件 {:+} bp   上限 {}   原产 {}   制造 {}   修复 {} bp   其他 {:+} bp   来源（实例, 效果） {:?}",r.name,d.day,o.uncapped,f.produced,o.event_bp,cap(o.event_cap),o.raw,o.manufactured,o.repair_bp,o.other_bp,o.sources)));
                }
            }
        }
    }
    if let Some(e) = &v.events {
        for s in &e.production {
            rows.push(Row::new(&s.event,format!("{}   {}   {:+} bp   上限 {}   实例 {} / 效果 {}   生效区间 [{}, {})   选项 {}   {}",s.region,s.resource,s.basis_points,cap(s.cap),s.instance,s.effect_index,s.start,s.end,s.option.as_deref().unwrap_or("—"),s.path.join(" → "))));
        }
    }
    if let Some(book) = host.definitions().technology()
        && let Ok(Some(t)) = host.technology()
    {
        for n in &book.projects {
            if let Some(k) = &n.output
                && let Some(end) = t.program.progress.get(&n.id).and_then(|p| p.completed)
            {
                rows.push(Row::new(
                    &n.name,
                    format!(
                        "{k}   +{} bp   第 {end} 日完成   {}   {}",
                        n.bonus_bp,
                        if u64::from(end) <= day {
                            "已生效"
                        } else {
                            "次日生效"
                        },
                        n.id
                    ),
                ));
            }
        }
    }
}
pub(super) fn receipts(host: &MapHost, before: u64) -> Option<String> {
    let tickets = host.tickets();
    let mut results = tickets
        .iter()
        .filter(|t| t.tick >= before)
        .filter_map(|t| t.receipt)
        .peekable();
    results.peek()?;
    let mut applied = 0;
    let mut refused = vec![];
    for r in results {
        if r.decision == Decision::Applied {
            applied += 1;
        } else {
            refused.push(format!("#{} {}", r.request, command::reason(r.decision)));
        }
    }
    Some(if refused.is_empty() {
        format!("本席已执行 {applied} 条")
    } else {
        format!("执行 {applied} · 拒绝 {} · {}", refused.len(), refused[0])
    })
}
fn records(host: &MapHost, tab: usize) -> Vec<Row> {
    let mut rows = vec![];
    let v = host.domestic().expect("valid strategy seat");
    match tab {
        0 => politics(host, &v, &mut rows),
        1 => budget(&v, &mut rows),
        2 => people(&v, &mut rows),
        3 => industry(host, &v, &mut rows),
        4 => building(host, &v, &mut rows),
        5 => research(host, &mut rows),
        _ => {
            for t in host.tickets() {
                let state = match t.receipt {
                    None => "待结算",
                    Some(r) if r.decision == Decision::Applied => "已执行",
                    Some(r) => command::reason(r.decision),
                };
                rows.push(Row::new(
                    format!("本席命令 #{}", t.request),
                    format!("第 {} 小时 · {state}", t.tick),
                ));
            }
            sources(host, &v, &mut rows);
        }
    }
    if rows.is_empty() {
        rows.push(Row::new(TABS[tab], "当前剧本与席位暂无可见记录"));
    }
    if v.next_tick >= v.end_tick {
        for r in &mut rows {
            r.buttons.clear();
        }
    }
    rows
}

fn clipped(s: &str, limit: usize) -> String {
    let mut n = 0;
    for (i, ch) in s.char_indices() {
        n += if ch.is_ascii() { 1 } else { 2 };
        if n > limit {
            return format!("{}…", &s[..i]);
        }
    }
    s.to_owned()
}
fn wrap_detail(s: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut row = String::new();
    let mut width = 0;
    for word in s.split_whitespace() {
        let measure = |ch: char| if ch.is_ascii() { 1 } else { 2 };
        if width > 0 && width + 1 + word.chars().map(measure).sum::<usize>() > 60 {
            lines.push(std::mem::take(&mut row));
            width = 0;
        }
        if width != 0 {
            row.push(' ');
            width += 1;
        }
        for ch in word.chars() {
            if width + measure(ch) > 60 {
                lines.push(std::mem::take(&mut row));
                width = 0;
            }
            row.push(ch);
            width += measure(ch);
        }
    }
    if !row.is_empty() {
        lines.push(row);
    }
    lines
}
impl Office {
    fn pages(&self) -> usize {
        self.rows.len().div_ceil(COUNT).max(1)
    }
    fn turn(&mut self, delta: isize) {
        self.page = self.page.saturating_add_signed(delta).min(self.pages() - 1);
    }
    fn expand(&mut self, index: usize, description: String) {
        let r = &self.rows[index];
        let s = if description.is_empty() {
            &r.title
        } else {
            &description
        };
        self.subject = r.title.clone();
        self.illustration = r.image.clone();
        self.detail = Some(self.page);
        self.page = 0;
        self.rows = wrap_detail(s)
            .into_iter()
            .map(|line| Row::new("", line))
            .collect();
    }
    fn draw(&self, b: &Board, c: &mut Canvas) {
        let v = b.view();
        c.backdrop();
        c.plate("modal_frame", [8., 62., 1264., 606.], 0.4);
        c.label(
            28.,
            34.,
            23.,
            GOLD,
            if self.council {
                "政务院"
            } else if self.command {
                "指挥部"
            } else {
                "内政厅"
            },
        );
        let caption = format!(
            "{}    /    {}  {:02} 时    /    可用资金 {}    /    已暂停",
            b.name(&v.seat),
            v.date,
            v.tick % 24,
            v.available
        );
        c.label(
            152.,
            34.,
            strategy::fit(&caption, 900., 18.),
            PAPER,
            caption,
        );
        c.button("secondary_button", [1090., 12., 164., 42.], false);
        c.label(
            1108.,
            33.,
            17.,
            GOLD,
            if self.detail.is_some() {
                "返回列表  Esc"
            } else {
                "返回地图  Esc"
            },
        );
        let tabs = if self.council {
            council::TABS
        } else if self.command {
            command::TABS
        } else {
            TABS
        };
        for (i, t) in tabs.iter().enumerate() {
            let x = 24. + 176. * i as f32;
            c.button("tabs", [x, 68., 170., 52.], i == self.tab);
            c.label(
                x + 56.,
                94.,
                18.,
                if i == self.tab { GOLD } else { PAPER },
                *t,
            );
            c.commands.spawn((
                Ink,
                Sprite {
                    image: self.icons[i].clone(),
                    custom_size: Some(Vec2::splat(38.)),
                    ..default()
                },
                point(Vec2::new(x + 27., 94.), 5.),
            ));
        }
        let offset = self.page * COUNT;
        let rows = &self.rows[offset..self.rows.len().min(offset + COUNT)];
        let graphic = if self.council {
            [
                "council",
                "negotiation",
                "treaty",
                "council",
                "ballot",
                "council",
                "treaty",
            ]
        } else if self.command {
            [
                "medium_tank",
                "cruiser_ship",
                "fighter",
                "landing_craft",
                "battlefield",
                "truck",
                "rifle",
            ]
        } else {
            [
                "ballot",
                "grain_depot",
                "housing",
                "workshop",
                "rebuilding",
                "workshop",
                "loading",
            ]
        }[self.tab];
        let emblem = if self.council {
            [
                "cabinet",
                "diplomacy",
                "sign",
                "agenda",
                "ledger",
                "delegate",
                "verify",
            ]
        } else if self.command {
            [
                "army", "fleet", "wing", "marines", "engaging", "supplied", "engineer",
            ]
        } else {
            [
                "politics",
                "treasury",
                "workers",
                "machines",
                "tools",
                "industrial_methods",
                "ledger",
            ]
        }[self.tab];
        let featured = rows
            .iter()
            .enumerate()
            .find(|(i, r)| r.image.is_some() && c.over([24., TOP + 59. * (*i as f32), 1226., 55.]))
            .map(|(_, r)| r)
            .or_else(|| rows.iter().find(|r| r.image.is_some()))
            .or(rows.first());
        let image = self
            .illustration
            .as_deref()
            .or_else(|| featured.and_then(|r| r.image.as_deref()));
        let wide = image.filter(|k| art::wide(k));
        c.plate("resource_bar", [24., 126., 1226., 120.], 1.);
        c.plate("image_frame", [29., 128., 278., 116.], 1.3);
        c.picture(
            if self.detail.is_some() {
                graphic
            } else {
                wide.unwrap_or(graphic)
            },
            [36., 135., 264., 102.],
            2.,
        );
        c.picture(
            image.filter(|k| !art::wide(k)).unwrap_or(emblem),
            [329., 150., 69., 69.],
            2.,
        );
        let title = if self.detail.is_some() {
            "档案明细"
        } else {
            tabs[self.tab]
        };
        c.label(423., 164., 24., GOLD, title);
        let headline = if self.detail.is_some() {
            &self.subject
        } else {
            featured.map_or("暂无记录", |r| r.title.as_str())
        };
        c.label(
            423.,
            207.,
            strategy::fit(headline, 570., 18.),
            PAPER,
            headline,
        );
        c.rect(1010., 145., 1., 80., BRASS);
        c.label(
            1040.,
            166.,
            16.,
            DIM,
            if self.detail.is_some() {
                "档案正文".into()
            } else {
                format!("共 {} 条记录", self.rows.len())
            },
        );
        c.label(
            1040.,
            204.,
            17.,
            GOLD,
            format!("第 {} / {} 页", self.page + 1, self.pages()),
        );
        if self.detail.is_some() {
            c.plate("agenda_frame", [24., TOP, 1226., 352.], 1.1);
            c.plate("image_frame", [48., 304., 506., 221.], 2.);
            c.picture(wide.unwrap_or(graphic), [58., 314., 486., 201.], 2.2);
            c.label(
                60.,
                558.,
                strategy::fit(headline, 480., 20.),
                GOLD,
                headline,
            );
            for (i, line) in rows.iter().enumerate() {
                c.label(
                    586.,
                    310. + i as f32 * 43.,
                    strategy::fit(&line.text, 617., 18.),
                    PAPER,
                    &line.text,
                );
            }
        }
        for (i, r) in self
            .rows
            .iter()
            .skip(self.page * COUNT)
            .take(COUNT)
            .enumerate()
        {
            if self.detail.is_some() {
                break;
            }
            let y = TOP + 59. * i as f32;
            {
                let area = [24., y, 1226., 55.];
                let key = if c.over(area) {
                    "list_row_hover"
                } else if i % 2 == 0 {
                    "list_row"
                } else {
                    "table_cell"
                };
                c.plate(key, area, 2.);
            }
            let title = clipped(&r.title, 30);
            let portrait = self.council
                && self.tab == 0
                && self.detail.is_none()
                && matches!(r.title.as_str(), "政府协调" | "经济工业" | "外交" | "军事");
            if portrait {
                c.plate("portrait_frame", [38., y + 2., 43., 51.], 3.1);
                c.commands.spawn((
                    Ink,
                    Sprite {
                        image: self.icons[7].clone(),
                        custom_size: Some(Vec2::new(35., 43.)),
                        ..default()
                    },
                    point(Vec2::new(61., y + 27.), 5.),
                ));
            }
            let event = matches!(r.buttons.first(), Some((_, Order::Event(..))));
            let has_icon = r.image.is_some() && !portrait;
            if event {
                c.picture("agenda", [44., y + 10., 34., 34.], 3.1);
            }
            if let Some(k) = r.image.as_deref().filter(|_| has_icon && !event) {
                if art::wide(k) {
                    c.picture(k, [35., y + 12., 72., 30.], 3.1);
                } else {
                    c.picture(k, [42., y + 8., 39., 39.], 3.1);
                }
            }
            c.label(
                if has_icon {
                    116.
                } else if portrait {
                    98.
                } else {
                    40.
                },
                y + 27.,
                strategy::fit(&title, if has_icon || portrait { 162. } else { 232. }, 18.),
                GOLD,
                if event {
                    format!("方案  {:02}", offset + i + 1)
                } else {
                    title
                },
            );
            let text = if event && rows.len() <= 3 {
                clipped(r.text.split("   截止").next().unwrap_or(&r.text), 74)
            } else {
                clipped(&r.text, if r.buttons.is_empty() { 116 } else { 80 })
            };
            c.label(
                290.,
                y + 27.,
                strategy::fit(&text, if r.buttons.is_empty() { 936. } else { 640. }, 17.),
                PAPER,
                text,
            );
            for (j, (name, _)) in r.buttons.iter().enumerate() {
                let x = 946. + 99. * j as f32;
                c.button("action_button", [x, y + 7., 92., 41.], false);
                c.label(x + 15., y + 27., 16., GREEN, *name);
            }
        }
        if self.detail.is_none()
            && rows.len() <= 3
            && let Some(r) = rows
                .iter()
                .enumerate()
                .find(|(i, _)| c.over([24., TOP + 59. * (*i as f32), 1226., 55.]))
                .map(|(_, r)| r)
                .or(featured)
            && matches!(r.buttons.first(), Some((_, Order::Event(..))))
        {
            c.plate("resource_bar", [24., 435., 1226., 160.], 1.4);
            c.picture("deadline", [49., 453., 36., 36.], 2.);
            c.label(102., 470., 19., GOLD, "执行条件与影响");
            let raw = r
                .text
                .split_once("   截止 ")
                .map_or(r.text.clone(), |(_, tail)| format!("截止 {tail}"));
            let effects = raw
                .split_whitespace()
                .map(|word| b.name(word))
                .collect::<Vec<_>>()
                .join(" ");
            for (i, line) in effects
                .chars()
                .take(145)
                .collect::<Vec<_>>()
                .chunks(73)
                .enumerate()
            {
                c.label(
                    56.,
                    516. + i as f32 * 35.,
                    16.,
                    PAPER,
                    line.iter().collect::<String>(),
                );
            }
        }
        c.rect(24., 610., 1226., 1., BRASS);
        c.label(52.,634.,16.,DIM,"命令先排队    /    句点结算一小时    /    B 部门末页查回执    /    返回地图 F5 保存队列");
        c.label(
            30.,
            697.,
            strategy::fit(&b.message, 825., 17.),
            GREEN,
            &b.message,
        );
        for (i, t) in ["上一页", "下一页", "到次日"].into_iter().enumerate() {
            let x = 900. + 118. * i as f32;
            c.button("secondary_button", [x, 677., 110., 40.], false);
            c.label(x + 26., 697., 17., PAPER, t);
        }
    }
}
impl Board {
    pub(super) fn detail_probe(&mut self) {
        assert!(self.office.active);
        self.office_click(Vec2::new(70., FIRST));
        assert!(self.office.detail.is_some());
    }
    pub(super) fn sync_office(&mut self) {
        if self.office.active {
            self.office.detail = None;
            self.reload_office();
        }
    }
    fn reload_office(&mut self) {
        self.office.illustration = None;
        self.office.rows = if self.office.council {
            council::records(self.host(), self.office.tab)
        } else if self.office.command {
            command::records(self.host(), self.view(), self.office.tab)
        } else {
            records(self.host(), self.office.tab)
        };
        if let Some(link) = self.host().definitions().corridor() {
            let names = [&link.source, &link.destination, &link.workshop]
                .map(|k| (k.clone(), self.name(k).to_owned()));
            for row in &mut self.office.rows {
                for (key, name) in &names {
                    row.text = row.text.replace(key, name);
                }
            }
        }
        self.office.turn(0);
        self.dirty = true;
    }
    fn office_tab(&mut self, tab: usize) {
        self.speed = 0;
        self.drag = None;
        self.office.active = true;
        self.office.tab = tab;
        self.office.page = 0;
        self.office.detail = None;
        self.message = "命令先排队，按句点推进一小时".into();
        self.reload_office();
    }
    fn leave_office(&mut self) {
        if let Some(p) = self.office.detail.take() {
            self.office.page = p;
            self.reload_office();
        } else {
            self.office = default();
            self.message = "已返回地图".into();
        }
    }
    fn order(&mut self, label: &str, order: Order) {
        match &order {
            Order::Locate(k) => {
                self.office = default();
                self.locate(k);
                self.dirty = true;
                return;
            }
            Order::OpenWorks | Order::OpenDiplomacy => {
                self.office = default();
                self.office.council = matches!(order, Order::OpenDiplomacy);
                self.office_tab(if self.office.council { 1 } else { 4 });
                return;
            }
            _ => {}
        }
        self.queue_order(order, label);
        self.reset_army();
        self.reload_office();
    }
    fn office_click(&mut self, p: Vec2) {
        if p.x >= 1090. && p.y <= 54. {
            self.leave_office();
        } else if (68. ..120.).contains(&p.y) && (24. ..1250.).contains(&p.x) {
            self.office_tab(((p.x - 24.) / 176.) as usize);
        } else if (677. ..717.).contains(&p.y) && (900. ..1250.).contains(&p.x) {
            match ((p.x - 900.) / 118.) as usize {
                0 => self.office.turn(-1),
                1 => self.office.turn(1),
                _ => {
                    if self.office.council {
                        self.council_advance();
                    } else {
                        self.advance(24 - (self.view().tick % 24) as u32);
                    }
                    self.office.detail = None;
                    self.reload_office();
                }
            }
        } else if self.office.detail.is_none()
            && (TOP..606.).contains(&p.y)
            && (24. ..1250.).contains(&p.x)
        {
            let i = self.office.page * COUNT + ((p.y - TOP) / 59.) as usize;
            let Some(r) = self.office.rows.get(i) else {
                return;
            };
            if p.x >= 946.
                && let Some((label, order)) = r.buttons.get(((p.x - 946.) / 99.) as usize)
            {
                if (p.x - 946.) % 99. < 92. && (7. ..48.).contains(&((p.y - TOP) % 59.)) {
                    self.order(label, order.clone());
                }
            } else {
                let description = r
                    .text
                    .split_whitespace()
                    .map(|word| self.name(word))
                    .collect::<Vec<_>>()
                    .join(" ");
                self.office.expand(i, description);
            }
        }
    }
    pub(super) fn office_input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        click: Option<Vec2>,
        delta: f32,
    ) -> bool {
        if !self.office.active {
            self.office.command = keys.just_pressed(KeyCode::KeyK)
                || click.is_some_and(|p| (1130. ..1250.).contains(&p.x) && p.y >= 680.);
            self.office.council = !self.office.command
                && (keys.just_pressed(KeyCode::KeyD)
                    || click.is_some_and(|p| (924. ..1030.).contains(&p.x) && p.y >= 680.));
            if !self.office.council
                && !self.office.command
                && !keys.just_pressed(KeyCode::KeyB)
                && !click.is_some_and(|p| p.x >= 808. && p.x < 916. && p.y >= 680.)
            {
                return false;
            }
            self.office_tab(0);
        } else if keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(if self.office.council {
                KeyCode::KeyD
            } else if self.office.command {
                KeyCode::KeyK
            } else {
                KeyCode::KeyB
            })
        {
            self.leave_office();
        } else if keys.just_pressed(KeyCode::Period) {
            self.advance(1);
            self.office.detail = None;
            self.reload_office();
        } else if let Some(p) = click {
            self.office_click(p);
        } else if delta != 0. {
            self.office.turn(if delta > 0. { -1 } else { 1 });
        } else {
            return true;
        }
        self.dirty = true;
        true
    }
    pub(super) fn draw_office(&mut self, c: &mut Canvas) {
        let images = &mut *c.images;
        if self.office.icons.is_empty() {
            macro_rules! icon {
                ($k:literal) => {
                    strategy::png(
                        images,
                        include_bytes!(concat!("../../../../art/round31/art.systems/", $k, ".png")),
                    )
                };
            }
            macro_rules! marker {
                ($k:literal) => {
                    strategy::png(
                        images,
                        include_bytes!(concat!(
                            "../../../../art/round34/art.military/",
                            $k,
                            ".png"
                        )),
                    )
                };
            }
            self.office.icons = if self.office.council {
                vec![
                    icon!("cabinet"),
                    icon!("diplomacy"),
                    icon!("propose"),
                    icon!("agenda"),
                    icon!("ledger"),
                    icon!("delegate"),
                    icon!("verify"),
                    strategy::png(
                        images,
                        include_bytes!("../../../../art/round29/art.ui/person_silhouette.png"),
                    ),
                ]
            } else if self.office.command {
                vec![
                    marker!("army"),
                    marker!("fleet"),
                    marker!("wing"),
                    marker!("marines"),
                    marker!("engaging"),
                    marker!("supplied"),
                    marker!("engineer"),
                ]
            } else {
                vec![
                    icon!("cabinet"),
                    icon!("budget"),
                    icon!("census"),
                    icon!("industry"),
                    icon!("build"),
                    icon!("research"),
                    icon!("verify"),
                ]
            };
        }
        self.office.draw(self, c);
    }
}

impl Board {
    // Two separate menu launches exercise the persisted campaign, including the seat.
    pub(super) fn check_pledges(&mut self, route: &str) {
        use game_protocol::campaign::{Outcome, Status};
        if route == "breach" {
            self.office_tab(3);
            for _ in 0..3 {
                let i = self
                    .office
                    .rows
                    .iter()
                    .position(|row| {
                        row.buttons
                            .iter()
                            .any(|(_, action)| matches!(action, Order::Repair(..)))
                    })
                    .unwrap();
                self.office.page = i / COUNT;
                self.office_click(Vec2::new(1080., FIRST + 59. * (i % COUNT) as f32));
                self.advance(1);
                self.reload_office();
            }
            assert_eq!(self.view().regions["earth:r_fra"].repair, Some(3000));
            self.office = default();
        }
        let end = if route == "transit" { 120 } else { 336 };
        self.advance((end - self.view().tick) as u32);
        let r = self.view().campaign.as_ref().unwrap();
        assert_eq!(self.view().tick, end);
        match route {
            "breach" => {
                assert_eq!(r.pledges[0].outcome, Outcome::Breached);
                assert_eq!(r.pledges[1].outcome, Outcome::Cancelled);
                assert_eq!(r.personal, Some(Status::Won));
                assert_eq!(r.shared, Some(Status::Lost));
            }
            "transit" => assert_eq!(r.pledges[0].outcome, Outcome::InTransit),
            "reserve" => {
                assert_eq!(r.shared, Some(Status::Lost));
                assert_eq!(r.pledges[1].outcome, Outcome::Fulfilled);
            }
            "success" => assert_eq!(r.shared, Some(Status::Won)),
            _ => panic!("unknown route"),
        }
        eprintln!(
            "pledge {route} day={} personal={:?} shared={:?} shipments={:?}",
            r.day, r.personal, r.shared, r.pledges
        );
        let g = &self.games[self.current];
        g.host.save(&g.save).unwrap();
        self.objectives.show();
    }
    pub(super) fn check_route(&mut self, option: u32) {
        let v = self.view();
        let (region, chosen, day_two) = match (v.end, option) {
            (720, 0) => ("ember.isles:mist", 18, 34),
            (720, 1) => ("ember.isles:mist", 32, 40),
            (2160, 0) => ("ns:r_lille", 96, 92),
            (2160, 1) => ("ns:r_lille", 84, 88),
            _ => panic!("unexpected campaign"),
        };
        eprintln!("seat {} flag {:?}", v.seat, super::strategy::flag(&v.seat));
        match v.tick {
            0 => {
                self.advance(1);
                self.office_tab(0);
                let i = self.office.rows.iter().position(|r| matches!(r.buttons.first(), Some((_,Order::Event(_,n))) if *n == option)).expect("agenda option");
                self.office.page = i / COUNT;
                self.office_click(Vec2::new(985., FIRST + 59. * (i % COUNT) as f32));
                self.advance(1);
                assert_eq!(self.view().tick, 2, "{}", self.message);
                assert_eq!(self.view().regions[region].stock, Some(chosen));
            }
            2 => {
                assert_eq!(v.regions[region].stock, Some(chosen));
                self.advance(46);
                assert_eq!(self.view().regions[region].stock, Some(day_two));
                self.advance(self.view().end as u32);
                assert_eq!(self.view().tick, self.view().end);
                assert_eq!(self.speed, 0);
            }
            _ => panic!("unexpected save hour"),
        }
        eprintln!(
            "hour {} region {} stock {:?}",
            self.view().tick,
            region,
            self.view().regions[region].stock
        );
        let game = &mut self.games[self.current];
        game.host.save(&game.save).unwrap();
    }

    pub(super) fn check_office(&mut self) {
        let before = self.host().domestic().unwrap();
        let tech = self.host().technology().unwrap();
        self.office_tab(0);
        for i in 0..TABS.len() {
            self.office_click(Vec2::new(75. + i as f32 * 176., 90.));
            assert_eq!(self.office.tab, i);
            assert!(!self.office.rows.is_empty());
            self.office_click(Vec2::new(72., FIRST));
            assert!(self.office.detail.is_some());
            self.leave_office();
        }
        self.office_tab(3);
        if let Some(i) = self
            .office
            .rows
            .iter()
            .position(|r| matches!(r.buttons.first(), Some((_, Order::Repair(..)))))
        {
            self.office.page = i / COUNT;
            self.office_click(Vec2::new(1080., FIRST + 59. * (i % COUNT) as f32));
            self.advance(1);
            assert_eq!(self.view().tick, before.next_tick + 1, "{}", self.message);
        }
        self.office_click(Vec2::new(1190., 677.));
        self.leave_office();
        assert!(!self.office.active);
        let game = &mut self.games[self.current];
        game.host.load(&game.save).unwrap();
        self.refresh(Ok(()), "");
        assert_eq!(before, self.host().domestic().unwrap());
        assert_eq!(tech, self.host().technology().unwrap());
        if let Ok(tab) = std::env::var("IF_COUNCIL_PROBE") {
            self.check_council(tab.parse().unwrap());
        } else if let Ok(tab) = std::env::var("IF_COMMAND_PROBE") {
            self.check_command(tab.parse().unwrap());
        } else if let Ok(i) = std::env::var("IF_OFFICE_PROBE") {
            let tab = i.parse::<usize>().unwrap().min(TABS.len() - 1);
            self.advance(1);
            if tab == 6 {
                self.office_tab(0);
                if let Some(i) = self
                    .office
                    .rows
                    .iter()
                    .position(|r| matches!(r.buttons.first(), Some((_, Order::Event(..)))))
                {
                    self.office.page = i / COUNT;
                    self.office_click(Vec2::new(985., FIRST + 59. * (i % COUNT) as f32));
                    self.advance(24 - (self.view().tick % 24) as u32);
                }
            }
            self.office_tab(tab);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detail_keeps_keys_and_wraps_long_unbroken_text() {
        let text = format!("{} ember.isles:water {}", "民".repeat(28), "岛".repeat(65));
        let lines = wrap_detail(&text);
        assert_eq!(lines[1], "ember.isles:water");
        assert_eq!(lines.concat(), text.replace(' ', ""));
        assert!(lines.iter().all(|s| s.chars().count() <= 30));
    }
    fn host(paths: &[&str]) -> MapHost {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        MapHost::for_strategy(
            game_content::load_packs(&paths.iter().map(|p| root.join(p)).collect::<Vec<_>>())
                .unwrap(),
        )
        .unwrap()
    }
    fn apply(h: &mut MapHost, tab: usize, name: &str) {
        let order = records(h, tab)
            .into_iter()
            .flat_map(|r| r.buttons)
            .find(|(n, _)| *n == name)
            .unwrap()
            .1;
        assert_eq!(h.govern(order).unwrap(), Decision::Applied);
    }
    #[test]
    fn agenda_changes_stock_and_exposes_named_source() {
        let mut h = host(&["ember.isles"]);
        h.switch("ember.isles:aurora").unwrap();
        h.step(1).unwrap();
        apply(&mut h, 0, "采纳");
        assert!(
            records(&h, 6)
                .iter()
                .any(|r| r.text.contains("clean_nets") && r.text.contains("+10000"))
        );
        h.step(46).unwrap();
        assert_eq!(
            h.view().unwrap().regions["ember.isles:mist"].stock,
            Some(34)
        );
        h.switch("ember.isles:basalt").unwrap();
        assert!(!records(&h, 6).iter().any(|r| r.text.contains("clean_nets")));
    }
    #[test]
    fn research_uses_channel_definitions() {
        let mut h = host(&["sample.northsea/channel.toml"]);
        h.switch("ns:fra").unwrap();
        apply(&mut h, 5, "应用");
        apply(&mut h, 5, "入队");
        assert_eq!(
            h.technology()
                .unwrap()
                .unwrap()
                .program
                .queue
                .unwrap()
                .len(),
            1
        );
        apply(&mut h, 5, "自动");
        assert!(h.technology().unwrap().unwrap().program.queue.is_none());
    }
    #[test]
    fn optional_systems_follow_pack() {
        let base = host(&["base"]);
        for i in [2, 4, 5] {
            assert!(records(&base, i).iter().all(|r| r.buttons.is_empty()));
        }
        let mut h = host(&["base", "sample.factory", "sample.population"]);
        let p = h.domestic().unwrap().policy.unwrap();
        apply(&mut h, 1, "切优先");
        assert_ne!(
            p.research_first,
            h.domestic().unwrap().policy.unwrap().research_first
        );
        apply(&mut h, 2, "轮换");
        let mut h = host(&["base", "sample.engineering"]);
        apply(&mut h, 4, "开工");
        assert_eq!(h.view().unwrap().tick, 1);
    }
}
