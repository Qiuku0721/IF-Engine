use super::*;
use game_content::campaign::Metric;
use game_session::map_view::campaign::{Frequency, Notice, Status};
#[derive(Default)]
pub(super) struct Panel {
    pub open: bool,
    pub(super) frequency: Option<Frequency>,
    page: usize,
}
impl Panel {
    pub fn show(&mut self) {
        self.open = true;
        self.page = 0;
    }
}
fn status(s: Option<Status>) -> (&'static str, u32) {
    match s {
        Some(Status::Won) => ("达成", GREEN),
        Some(Status::Lost) => ("失败", 0xff9582),
        Some(Status::Pending) => ("进行中", GOLD),
        None => ("无目标", DIM),
    }
}
impl Board {
    pub(super) fn objective_input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        click: Option<Vec2>,
        wheel: f32,
    ) -> bool {
        let Some(book) = &self.view().campaign else {
            return false;
        };
        let current = self.objectives.frequency.unwrap_or(book.frequency);
        let hit = |x: f32, w: f32| click.is_some_and(|p| p.y >= 675. && (x..x + w).contains(&p.x));
        if !self.objectives.open {
            if !keys.just_pressed(KeyCode::KeyG) && !hit(508., 184.) {
                return false;
            }
            self.objectives.show();
            self.speed = 0;
        } else if keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::KeyG)
            || hit(1080., 170.)
        {
            self.objectives.open = false;
        } else if keys.just_pressed(KeyCode::KeyM) || hit(20., 300.) {
            self.objectives.frequency = Some(match current {
                Frequency::Recommended => Frequency::Focus,
                Frequency::Focus => Frequency::Weekly,
                Frequency::Weekly => Frequency::Recommended,
            });
            let game = &mut self.games[self.current];
            game.view.campaign = game
                .host
                .report(self.objectives.frequency)
                .expect("valid seat");
            self.objectives.page = 0;
        } else if keys.just_pressed(KeyCode::PageDown) || wheel < 0. || hit(740., 125.) {
            self.objectives.page += 1;
        } else if keys.just_pressed(KeyCode::PageUp) || wheel > 0. || hit(570., 125.) {
            self.objectives.page = self.objectives.page.saturating_sub(1);
        } else {
            return true;
        }
        self.dirty = true;
        true
    }
    pub(super) fn goal_condition(
        &self,
        p: &game_protocol::campaign::Progress,
        r: &game_protocol::campaign::Report,
    ) -> String {
        match &p.goal.metric {
            Metric::Stock(n) => format!("库存 {} / {n}", p.actual),
            Metric::RepairPoints(n) => format!("累计维修点 {} / {n}", p.actual),
            Metric::Control(k) => format!(
                "由{}控制 · {}",
                self.name(k),
                if p.actual == 1 { "是" } else { "否" }
            ),
            Metric::All(ids) | Metric::Any(ids) => {
                let rule = if matches!(p.goal.metric, Metric::All(_)) {
                    "全部"
                } else {
                    "任选一项"
                };
                let names = ids
                    .iter()
                    .filter_map(|id| r.progress.iter().find(|p| &p.goal.id == id))
                    .map(|p| p.goal.title.as_str())
                    .collect::<Vec<_>>()
                    .join("、");
                format!("{rule} · 已达成 {} 项 · {names}", p.actual)
            }
            Metric::Delivered(id) => {
                let Some(a) = r.pledges.iter().find(|a| a.terms.id == *id) else {
                    return "未公开".into();
                };
                use game_protocol::campaign::Outcome::*;
                let status = match a.outcome {
                    Conditional => "待前约履行",
                    Scheduled => "待发运",
                    InTransit if a.balance.sent == 0 => "未发出",
                    InTransit => "在途",
                    Fulfilled => "已履约",
                    Breached => "违约",
                    Cancelled => "前约未履行，已取消",
                };
                format!(
                    "{status} · 发运日 {} · 发出 {} · 签收 {}/{} · 保留 {}",
                    a.dispatch_day,
                    a.balance.sent,
                    a.balance.received,
                    a.terms.quantity,
                    a.terms.reserve
                )
            }
        }
    }
    pub(super) fn draw_objectives(&mut self, c: &mut Canvas) {
        let r = self.games[self.current].view.campaign.as_ref().unwrap();
        let pages = r
            .progress
            .len()
            .div_ceil(5)
            .max(r.messages.len().div_ceil(10))
            .max(1);
        self.objectives.page = self.objectives.page.min(pages - 1);
        let page = self.objectives.page;
        c.backdrop();
        c.plate("modal_frame", [8., 62., 1264., 606.], 0.4);
        c.label(
            32.,
            34.,
            25.,
            PAPER,
            if r.finished {
                "战役结算"
            } else {
                "国家目标"
            },
        );
        c.label(
            213.,
            34.,
            19.,
            GOLD,
            format!(
                "{}    第 {} / {} 天",
                self.name(&self.view().seat),
                r.day,
                self.view().end / 24
            ),
        );
        for (x, name, v) in [(660., "个人", r.personal), (940., "共同", r.shared)] {
            let (s, color) = status(v);
            c.label(x, 34., 20., color, format!("{name}  ·  {s}"));
        }
        c.label(
            42.,
            98.,
            20.,
            GREEN,
            "目标进度    /    日末累计，条件项只参与组合判定",
        );
        c.label(724., 98., 20., GREEN, "战局消息    /    最新在前");
        c.rect(700., 90., 1., 548., 0x496069);
        for (i, p) in r.progress.iter().skip(page * 5).take(5).enumerate() {
            let y = 122. + i as f32 * 104.;
            let g = &p.goal;
            let (s, color) = status(Some(p.status));
            let scope = if g.component {
                "条件"
            } else if g.country.is_some() {
                "个人"
            } else {
                "共同"
            };
            c.plate("resource_bar", [29., y, 652., 99.], 1.);
            let title = format!("{scope}   {}", g.title);
            c.label(48., y + 23., strategy::fit(&title, 480., 18.), PAPER, title);
            c.label(588., y + 23., 16., color, s);
            let aim = self.goal_condition(p, r);
            let condition = if matches!(g.metric, Metric::Any(_) | Metric::All(_)) {
                aim
            } else {
                format!("{}    {aim}", self.name(&g.region))
            };
            c.label(
                48.,
                y + 50.,
                strategy::fit(&condition, 595., 16.),
                DIM,
                condition,
            );
            let left = g.required_days.saturating_sub(p.days);
            c.label(
                48.,
                y + 76.,
                15.,
                color,
                format!(
                    "第 {} 天截止    累计 {} 天，要求 {} 天    还需 {left} 天    剩余 {} 天",
                    g.deadline, p.days, g.required_days, p.remaining
                ),
            );
        }
        if r.messages.is_empty() {
            c.label(726., 160., 17., DIM, "首日结束后记录目标变化和期限提醒。");
        }
        for (i, m) in r.messages.iter().rev().skip(page * 10).take(10).enumerate() {
            let y = 144. + i as f32 * 51.;
            let (kind, color) = match m.kind {
                Notice::RepairChanged(_) => ("调整维修比例", GOLD),
                Notice::Reached => ("开始达标", GREEN),
                Notice::Interrupted => ("尚未达标", DIM),
                Notice::LastChance => ("此后每天必须达标", GOLD),
                Notice::Won => ("目标达成", GREEN),
                Notice::Lost => ("剩余天数不足", 0xff9582),
                Notice::Weekly => ("周报", GOLD),
                Notice::Final => ("终局", GOLD),
            };
            c.label(724., y, 16., color, format!("第 {} 天   {kind}", m.day));
            let text = if let Some(g) = r
                .progress
                .iter()
                .find(|p| Some(&p.goal.id) == m.goal.as_ref())
            {
                if let Notice::RepairChanged(bp) = m.kind {
                    format!(
                        "{}    维修 {}%    日末值 {}",
                        g.goal.title,
                        f32::from(bp) / 100.,
                        m.actual
                    )
                } else {
                    format!(
                        "{}    当日值 {}    累计 {} 天",
                        g.goal.title, m.actual, m.days
                    )
                }
            } else {
                format!("已达成 {} / {} 项目标", m.actual, m.days)
            };
            c.label(724., y + 21., strategy::fit(&text, 500., 15.), PAPER, text);
        }
        let freq = match r.frequency {
            Frequency::Recommended => "推荐",
            Frequency::Focus => "仅关键消息",
            Frequency::Weekly => "周报与关键消息",
        };
        for (x, w, label) in [
            (20., 300., format!("M    消息偏好    {freq}")),
            (570., 125., "上一页".into()),
            (740., 125., "下一页".into()),
            (1080., 170., "G    返回地图".into()),
        ] {
            c.button("action_button", [x, 680., w, 36.], false);
            c.label(x + 16., 698., 15., GOLD, label);
        }
        c.label(882., 697., 15., PAPER, format!("{} / {pages}", page + 1));
    }
}
