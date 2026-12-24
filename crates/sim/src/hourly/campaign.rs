//! Sample once at the end of each committed day. Reports are pure projections:
//! reopening a save or changing message frequency never applies a result twice.
pub use super::pledge::{Outcome, Statement};
use super::*;
pub use game_content::campaign::Frequency;
use game_content::campaign::{Metric, Objective};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Ledger(Vec<Vec<u64>>);
impl Ledger {
    pub(super) fn new(n: usize) -> Self {
        Self(vec![vec![]; n])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub goal: Objective,
    pub actual: u64,
    pub days: u32,
    pub remaining: u32,
    pub status: Status,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Pending,
    Won,
    Lost,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub day: u32,
    pub goal: Option<String>,
    pub kind: Notice,
    pub actual: u64,
    pub days: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    RepairChanged(u16),
    Reached,
    Interrupted,
    LastChance,
    Won,
    Lost,
    Weekly,
    Final,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pledges: Vec<Statement>,
    pub day: u32,
    pub finished: bool,
    pub personal: Option<Status>,
    pub shared: Option<Status>,
    pub frequency: Frequency,
    pub progress: Vec<Progress>,
    pub messages: Vec<Message>,
}

fn opponent_order(profile: &game_content::campaign::Strategy) -> ControlOrder {
    ControlOrder::National(Mandate {
        stock_target: Some(profile.stock_target),
        repair_max_bp: profile.repair_max_bp,
        ..Default::default()
    })
}
impl State {
    pub(super) fn assign_opponents(&mut self, c: &Validated) -> Result<()> {
        let Some(book) = &c.extensions().campaign else {
            return Ok(());
        };
        for (key, profile) in &book.opponents {
            let i = c
                .scenario()
                .countries
                .iter()
                .position(|k| k == key)
                .ok_or("missing opponent")?;
            let cmd = SetControl {
                request: 1,
                government: self.seats[i].government,
                order: opponent_order(profile),
            };
            if self.apply_control(c, SeatId(i as u32), cmd)?.decision != Decision::Applied {
                return Err("failed to assign opponent".into());
            }
        }
        Ok(())
    }
    fn reading(&self, c: &Validated, g: &Objective) -> u64 {
        let i = c
            .scenario()
            .regions
            .binary_search_by_key(&&g.region, |r| &r.id)
            .expect("validated objective region");
        let r = &self.regions[i];
        match &g.metric {
            Metric::Delivered(id) => {
                let book = c.extensions().campaign.as_ref().unwrap();
                self.pledges[book.pledges.iter().position(|p| &p.id == id).unwrap()].received
            }
            Metric::All(ids) | Metric::Any(ids) => {
                let b = c.extensions().campaign.as_ref().unwrap();
                let log = &self.campaign.as_ref().unwrap().0;
                ids.iter()
                    .filter(|id| {
                        let j = b.goals.iter().position(|x| x.id == **id).unwrap();
                        let child = &b.goals[j];
                        let threshold = b.target(child);
                        log[j]
                            .iter()
                            .filter(|&&v| v >= threshold)
                            .nth(child.required_days as usize - 1)
                            .is_some()
                    })
                    .count() as u64
            }
            Metric::Stock(_) => r.industry.stock,
            Metric::RepairPoints(_) => r.industry.repair_points,
            Metric::Control(key) => u64::from(
                c.scenario().countries
                    [self.governments[r.controller.slot as usize].country.0 as usize]
                    == *key,
            ),
        }
    }
    pub(super) fn score_day(&mut self, c: &Validated) {
        let Some(book) = &c.extensions().campaign else {
            return;
        };
        for combined in [false, true] {
            for (i, g) in book.goals.iter().enumerate() {
                if matches!(g.metric, Metric::All(_) | Metric::Any(_)) != combined {
                    continue;
                }
                if self.next_tick / 24 <= u64::from(g.deadline) {
                    let n = self.reading(c, g);
                    self.campaign.as_mut().unwrap().0[i].push(n);
                }
            }
        }
    }
    pub(super) fn validate_campaign(&self, c: &Validated) -> Result<()> {
        match (&self.campaign, &c.extensions().campaign) {
            (None, None) => Ok(()),
            (Some(log), Some(book)) if log.0.len() == book.goals.len() => {
                if self.next_tick > 0 {
                    for (i, key) in c.scenario().countries.iter().enumerate() {
                        if let Some(profile) = book.opponents.get(key) {
                            let initial = self
                                .controllers
                                .as_ref()
                                .and_then(|v| v.get(i))
                                .and_then(|desk| desk.history.get(&1));
                            if !initial.is_some_and(|(cmd, r)| {
                                r.tick == 0
                                    && r.decision == Decision::Applied
                                    && cmd.order == opponent_order(profile)
                            }) {
                                return Err(format!("invalid opponent mandate {key}"));
                            }
                        }
                    }
                }
                for (g, values) in book.goals.iter().zip(&log.0) {
                    if let Metric::All(ids) | Metric::Any(ids) = &g.metric {
                        let mut expected = vec![0u64; values.len()];
                        for id in ids {
                            let j = book.goals.iter().position(|x| &x.id == id).unwrap();
                            let child = &book.goals[j];
                            let threshold = book.target(child);
                            if let Some((won, _)) = log.0[j]
                                .iter()
                                .enumerate()
                                .filter(|(_, v)| **v >= threshold)
                                .nth(child.required_days as usize - 1)
                            {
                                for n in expected.iter_mut().skip(won) {
                                    *n += 1;
                                }
                            }
                        }
                        if &expected != values {
                            return Err(format!("invalid combined score {}", g.id));
                        }
                    }
                    if matches!(g.metric, Metric::Delivered(_))
                        && values.iter().enumerate().any(|(day, &n)| {
                            n != if day + 1 == g.deadline as usize {
                                self.reading(c, g)
                            } else {
                                0
                            }
                        })
                    {
                        return Err(format!("invalid delivery score {}", g.id));
                    }
                    if values.len() as u64 != (self.next_tick / 24).min(u64::from(g.deadline))
                        || (matches!(g.metric, Metric::Control(_)) && values.iter().any(|&x| x > 1))
                    {
                        return Err(format!("invalid campaign timeline {}", g.id));
                    }
                }
                Ok(())
            }
            _ => Err("campaign ledger mismatch".into()),
        }
    }
}
impl Engine {
    pub(super) fn human_input(&self, s: SeatId) -> Result<()> {
        if self
            .content
            .scenario()
            .countries
            .get(s.0 as usize)
            .is_some_and(|k| self.content.computer(k))
        {
            return Err("computer seat is reserved".into());
        }
        Ok(())
    }
    pub fn campaign_report(
        &self,
        seat: SeatId,
        frequency: Option<Frequency>,
    ) -> Result<Option<Report>> {
        let Some(book) = &self.content.extensions().campaign else {
            return Ok(None);
        };
        let country = self
            .content
            .scenario()
            .countries
            .get(seat.0 as usize)
            .ok_or("unknown campaign seat")?;
        let log = self.state.campaign.as_ref().ok_or("missing ledger")?;
        let day = (self.next_tick() / 24) as u32;
        let finished = day == self.content.scenario().days;
        let frequency = frequency.unwrap_or(book.messages);
        let mut messages = vec![];
        let mut progress = vec![];
        for (g, values) in book.goals.iter().zip(&log.0) {
            if g.country.as_ref().is_some_and(|k| k != country) {
                continue;
            }
            if frequency == Frequency::Recommended
                && matches!(g.metric, Metric::Stock(_) | Metric::RepairPoints(_))
            {
                for (cmd, receipt) in self.state.seats[seat.0 as usize].history.values() {
                    let d = (receipt.tick / 24 + 1) as u32;
                    if receipt.decision == Decision::Applied
                        && d as usize <= values.len()
                        && self
                            .content
                            .scenario()
                            .regions
                            .get(cmd.region.0 as usize)
                            .is_some_and(|r| r.id == g.region)
                    {
                        messages.push(Message {
                            day: d,
                            goal: Some(g.id.clone()),
                            kind: Notice::RepairChanged(cmd.value_bp),
                            actual: values[d as usize - 1],
                            days: values[..d as usize]
                                .iter()
                                .filter(|&&n| n >= book.target(g))
                                .count() as u32,
                        });
                    }
                }
            }
            let threshold = book.target(g);
            let mut days = 0;
            let mut previous = false;
            let mut status = Status::Pending;
            for (i, &actual) in values.iter().enumerate() {
                let d = i as u32 + 1;
                let pass = actual >= threshold;
                days += u32::from(pass);
                if status != Status::Pending {
                    continue;
                }
                let possible = days + g.deadline - d;
                let kind = if days >= g.required_days {
                    status = Status::Won;
                    Notice::Won
                } else if possible < g.required_days {
                    status = Status::Lost;
                    Notice::Lost
                } else if possible == g.required_days && (d == 1 || !pass) {
                    Notice::LastChance
                } else if frequency == Frequency::Recommended && (pass != previous || d == 1) {
                    if pass {
                        Notice::Reached
                    } else {
                        Notice::Interrupted
                    }
                } else {
                    previous = pass;
                    continue;
                };
                previous = pass;
                messages.push(Message {
                    day: d,
                    goal: Some(g.id.clone()),
                    kind,
                    actual,
                    days,
                });
            }
            progress.push(Progress {
                goal: g.clone(),
                actual: values
                    .last()
                    .copied()
                    .unwrap_or_else(|| self.state.reading(&self.content, g)),
                days,
                remaining: g.deadline.saturating_sub(day),
                status,
            });
        }
        if frequency != Frequency::Focus {
            for d in (7..=day).step_by(7) {
                if finished && d == day {
                    continue;
                }
                let count = messages
                    .iter()
                    .filter(|m| {
                        m.day <= d
                            && m.kind == Notice::Won
                            && progress
                                .iter()
                                .any(|p| !p.goal.component && Some(&p.goal.id) == m.goal.as_ref())
                    })
                    .count();
                messages.push(Message {
                    day: d,
                    goal: None,
                    kind: Notice::Weekly,
                    actual: count as u64,
                    days: progress.iter().filter(|p| !p.goal.component).count() as u32,
                });
            }
        }
        messages.sort_by_key(|m| m.day);
        if finished {
            messages.push(Message {
                day,
                goal: None,
                kind: Notice::Final,
                actual: progress
                    .iter()
                    .filter(|p| !p.goal.component && p.status == Status::Won)
                    .count() as u64,
                days: progress.iter().filter(|p| !p.goal.component).count() as u32,
            });
        }
        let result = |personal: bool| {
            let rows = progress
                .iter()
                .filter(|p| !p.goal.component && p.goal.country.is_some() == personal);
            if rows.clone().count() == 0 {
                None
            } else if rows.clone().any(|p| p.status == Status::Lost) {
                Some(Status::Lost)
            } else if rows.clone().all(|p| p.status == Status::Won) {
                Some(Status::Won)
            } else {
                Some(Status::Pending)
            }
        };
        Ok(Some(Report {
            pledges: self.state.statements(&self.content, book, country),
            day,
            finished,
            frequency,
            personal: result(true),
            shared: result(false),
            progress,
            messages,
        }))
    }
}
