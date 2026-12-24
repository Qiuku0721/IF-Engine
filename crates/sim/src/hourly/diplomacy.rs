//! W01–W04. Signatures identify historical governments. Continuing rights and
//! debts follow the legal successor in the same slot, never a partition.
use super::*;
use std::collections::BTreeSet;
mod check;
mod settlement;

macro_rules! record {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),* }
    };
}
record!(SetDiplomacy {
    request: u64,
    government: GovernmentId,
    order: DiplomaticOrder
});
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DiplomaticOrder {
    Declare {
        target: GovernmentId,
        goal: String,
        areas: Vec<String>,
        breach: bool,
    },
    Join {
        war: u64,
        ally: GovernmentId,
        goal: String,
        breach: bool,
    },
    Surrender {
        war: u64,
    },
    Draft(Terms),
    Propose {
        revision: u64,
        digest: String,
    },
    Revise {
        revision: u64,
        digest: String,
        terms: Terms,
    },
    Approve {
        revision: u64,
        digest: String,
    },
    Reject {
        revision: u64,
    },
    Exit {
        revision: u64,
        breach: bool,
    },
}
record!(Terms{parties:Vec<GovernmentId>,public:bool,deadline:u64,until:Option<u64>,clauses:Vec<Clause>});
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Clause {
    JointWorks,
    NonAggression,
    Neutrality,
    Alliance,
    Recognition {
        recognizer: u32,
        subject: u32,
    },
    Guarantee {
        protector: u32,
        protected: u32,
    },
    Passage {
        host: u32,
        guest: u32,
        region: RegionId,
    },
    Base {
        host: u32,
        guest: u32,
        region: RegionId,
    },
    Command {
        owner: u32,
        ally: u32,
        unit: UnitId,
    },
    License {
        agreement: String,
    },
    Embargo {
        contract: String,
    },
    Freight {
        contract: String,
        action: FreightAction,
    },
    Ceasefire {
        war: u64,
        areas: Vec<String>,
    },
    Peace {
        war: u64,
        withdraw_hours: Option<u32>,
    },
    Territory {
        region: RegionId,
        expected: u32,
        owner: CountryId,
        controller: u32,
    },
    Release {
        holder: u32,
        owner: u32,
        equipment: bool,
    },
    Payment {
        payer: u32,
        payee: u32,
        total: u64,
        installment: u64,
        period: u32,
    },
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FreightAction {
    Freeze,
    Resume,
    Confiscate,
    TransferSupplier(u32),
    TransferRecipient(u32),
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Status {
    Draft,
    Proposed,
    Approved,
    Active,
    Terminated,
    Completed,
    Breached,
    Expired,
    Invalidated,
    Superseded,
    Rejected,
}
record!(Signature {
    seat: SeatId,
    government: GovernmentId,
    request: u64,
    tick: u64,
    digest: String
});
record!(Treaty{id:u64,revision:u64,replaces:Option<u64>,author:GovernmentId,created:u64,terms:Terms,digest:String,signatures:Vec<Signature>,status:Status,effective:Option<u64>,ended:Option<u64>,responsible:Option<u32>});
impl Treaty {
    fn digest(&self) -> String {
        let bytes = serde_json::to_vec(&(
            self.id,
            self.revision,
            self.replaces,
            self.author,
            self.created,
            &self.terms,
        ))
        .unwrap();
        blake3::hash(&bytes).to_hex().to_string()
    }
    fn party(&self, slot: u32) -> bool {
        self.terms.party(slot)
    }
    fn close(&mut self, status: Status, tick: u64, actor: Option<u32>) {
        self.status = status;
        self.ended = Some(tick);
        self.responsible = actor;
    }
}
impl Terms {
    pub(super) fn party(&self, slot: u32) -> bool {
        self.parties.iter().any(|g| g.slot == slot)
    }
    fn peace(&self) -> bool {
        self.clauses
            .iter()
            .any(|x| matches!(x, Clause::Peace { .. }))
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WarStatus {
    War,
    Ceasefire,
    Surrender,
    Peace,
    Ended,
}
record!(Belligerent {
    government: GovernmentId,
    side: u8,
    joined: u64,
    goal: String
});
record!(War{id:u64,members:Vec<Belligerent>,areas:Vec<String>,status:WarStatus,surrendered:Option<u32>,peace:Option<u64>});
impl War {
    pub(super) fn side(&self, slot: u32) -> Option<usize> {
        self.members
            .iter()
            .find(|m| m.government.slot == slot)
            .map(|m| m.side as usize)
    }
    pub(super) fn opposing(&self, a: u32, b: u32) -> bool {
        matches!((self.side(a),self.side(b)),(Some(i),Some(j)) if i!=j)
    }
    fn fighting(&self) -> bool {
        self.status == WarStatus::War
    }
}
record!(Debt {
    revision: u64,
    clause: usize,
    payer: u32,
    payee: u32,
    total: u64,
    paid: u64,
    due: u64,
    arrears: u64
});
record!(Transfer {
    revision: u64,
    clause: usize,
    tick: u64,
    amount: u64
});
record!(Withdrawal {
    unit: UnitId,
    owner: u32,
    host: u32,
    deadline: u64,
    detained: bool
});
record!(ForeignDecision{seat:SeatId,government:GovernmentId,request:u64,effective:u64,applied:Option<bool>});
record!(Relation{government:GovernmentId,country:CountryId,opposed:bool,recognized:bool,agreements:Vec<u64>,guarantees:Vec<u64>,breaches:u32});
record!(DiplomacyView{government:GovernmentId,relations:Vec<Relation>,wars:Vec<War>,negotiating:Vec<u64>,treaties:Vec<Treaty>,debts:Vec<Debt>,payments:Vec<Transfer>,withdrawals:Vec<Withdrawal>,suspended_commands:Vec<u64>,decisions:Vec<ForeignDecision>});

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Diplomacy {
    pub(super) history: Vec<BTreeMap<u64, (SetDiplomacy, Receipt)>>,
    decisions: Vec<ForeignDecision>,
    wars: Vec<War>,
    treaties: Vec<Treaty>,
    debts: Vec<Debt>,
    payments: Vec<Transfer>,
    pub(super) owners: Vec<CountryId>,
    withdrawals: Vec<Withdrawal>,
    suspended: BTreeSet<u64>,
}
fn goal_valid(goal: &str) -> bool {
    !goal.trim().is_empty() && goal.len() <= 256
}
fn zones_valid(c: &Validated, areas: &[String]) -> bool {
    areas.iter().collect::<BTreeSet<_>>().len() == areas.len()
        && areas.iter().all(|k| {
            c.geography().unwrap().land.contains(k)
                || c.joint().is_some_and(|b| b.sectors.contains_key(k))
        })
}
impl Diplomacy {
    fn opening(c: &Validated) -> Vec<War> {
        let b = c.diplomacy().unwrap();
        let mut wars = vec![];
        if let Some(goal) = &b.opening_goal {
            let [a, z] = c.battle().unwrap().sides.clone().map(|k| GovernmentId {
                slot: country(c, &k).0,
                generation: 1,
            });
            wars.push(Self::war(1, a, z, goal.clone(), vec![], 0));
        }
        wars
    }
    pub(super) fn new(c: &Validated) -> Option<Self> {
        c.diplomacy()?;
        let wars = Self::opening(c);
        Some(Self {
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
            decisions: vec![],
            wars,
            treaties: vec![],
            debts: vec![],
            payments: vec![],
            owners: c
                .scenario()
                .regions
                .iter()
                .map(|r| country(c, &r.owner))
                .collect(),
            withdrawals: vec![],
            suspended: BTreeSet::new(),
        })
    }
    fn war(
        id: u64,
        a: GovernmentId,
        b: GovernmentId,
        goal: String,
        areas: Vec<String>,
        joined: u64,
    ) -> War {
        War {
            id,
            areas,
            members: vec![
                Belligerent {
                    government: a,
                    side: 0,
                    joined,
                    goal,
                },
                Belligerent {
                    government: b,
                    side: 1,
                    joined,
                    goal: "defence".into(),
                },
            ],
            status: WarStatus::War,
            surrendered: None,
            peace: None,
        }
    }
    pub(super) fn current(&self) -> Option<&War> {
        self.wars.last().filter(|w| w.peace.is_none())
    }
    pub(super) fn open(&self, area: &str) -> bool {
        let Some(war) = self.current().filter(|w| w.fighting()) else {
            return false;
        };
        if !war.areas.is_empty() && !war.areas.iter().any(|k| k == area) {
            return false;
        }
        !self.grants().any(|x| match x {
            Clause::Ceasefire { war: id, areas } => {
                *id == war.id && (areas.is_empty() || areas.iter().any(|k| k == area))
            }
            _ => false,
        })
    }
    pub(super) fn cooperating(&self, a: GovernmentId, b: GovernmentId) -> bool {
        self.treaties.iter().any(|t| {
            t.status == Status::Active
                && t.terms.parties.contains(&a)
                && t.terms.parties.contains(&b)
                && t.terms.clauses.contains(&Clause::JointWorks)
        })
    }
    pub(super) fn grants(&self) -> impl Iterator<Item = &Clause> {
        self.treaties
            .iter()
            .filter(|t| t.status == Status::Active)
            .flat_map(move |t| {
                t.terms.clauses.iter().filter(move |x| {
                    !matches!(x, Clause::Command { .. }) || !self.suspended.contains(&t.revision)
                })
            })
    }
    fn global_truce(&self, id: u64) -> bool {
        self.grants()
            .any(|x| matches!(x,Clause::Ceasefire{war,areas} if *war==id&&areas.is_empty()))
    }
    fn visible(&self, g: u32) -> impl Iterator<Item = &Treaty> {
        self.treaties.iter().filter(move |t| {
            if t.signatures.is_empty() {
                t.author.slot == g
            } else {
                t.party(g) || t.terms.public
            }
        })
    }
    fn prohibited(&self, a: u32, b: u32) -> Vec<usize> {
        self.treaties
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.status == Status::Active
                    && t.party(a)
                    && t.party(b)
                    && t.terms.clauses.iter().any(|x| {
                        matches!(
                            x,
                            Clause::JointWorks
                                | Clause::NonAggression
                                | Clause::Neutrality
                                | Clause::Alliance
                                | Clause::Command { .. }
                                | Clause::Base { .. }
                                | Clause::Passage { .. }
                                | Clause::Guarantee { .. }
                        )
                    })
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn issue(&mut self, w: &State, c: &Validated, seat: SeatId, cmd: &SetDiplomacy) -> Decision {
        use Decision::*;
        use DiplomaticOrder::*;
        use Status::*;
        let g = cmd.government;
        let now = w.next_tick;
        let sign = |t: &mut Treaty| {
            t.signatures.push(Signature {
                seat,
                government: g,
                request: cmd.request,
                tick: now,
                digest: t.digest.clone(),
            });
            if t.signatures.len() == t.terms.parties.len() {
                t.status = Approved;
                t.effective = Some(now + 1)
            } else {
                t.status = Proposed
            }
        };
        let get = |n: &u64| {
            self.treaties
                .iter()
                .position(|t| t.revision == *n && t.party(g.slot))
        };
        match &cmd.order {
            DiplomaticOrder::Draft(terms) | Revise { terms, .. } => {
                if !terms.parties.contains(&g) || !self.valid_terms(w, c, terms) {
                    return InvalidOrder;
                }
                let revision = self.treaties.len() as u64 + 1;
                let mut t = Treaty {
                    id: revision,
                    revision,
                    replaces: None,
                    author: g,
                    created: now,
                    terms: terms.clone(),
                    digest: String::new(),
                    signatures: vec![],
                    status: Status::Draft,
                    effective: None,
                    ended: None,
                    responsible: None,
                };
                if let Revise {
                    revision, digest, ..
                } = &cmd.order
                {
                    let Some(i) = get(revision) else {
                        return Unauthorized;
                    };
                    let prior = &self.treaties[i];
                    if prior.digest != *digest
                        || !matches!(prior.status, Proposed | Active)
                        || !prior
                            .terms
                            .parties
                            .iter()
                            .map(|g| g.slot)
                            .eq(terms.parties.iter().map(|g| g.slot))
                    {
                        return Conflict;
                    }
                    t.id = prior.id;
                    if prior.status == Active {
                        // Executed transfers cannot be undone by an amendment.
                        if prior.terms.clauses.iter().any(|x| {
                            matches!(
                                x,
                                Clause::Payment { .. }
                                    | Clause::Peace { .. }
                                    | Clause::Territory { .. }
                                    | Clause::Freight { .. }
                                    | Clause::Release { .. }
                            )
                        }) || self
                            .treaties
                            .iter()
                            .any(|x| x.id == prior.id && matches!(x.status, Proposed | Approved))
                        {
                            return Conflict;
                        }
                        t.replaces = Some(prior.revision);
                    } else {
                        t.replaces = prior.replaces;
                        self.treaties[i].close(Superseded, now, None);
                    }
                }
                t.digest = t.digest();
                if t.id != t.revision {
                    sign(&mut t)
                }
                self.treaties.push(t);
            }
            Propose { revision, digest } | Approve { revision, digest } => {
                let Some(i) = get(revision) else {
                    return Unauthorized;
                };
                let t = &self.treaties[i];
                if digest != &t.digest || t.signatures.iter().any(|s| s.government.slot == g.slot) {
                    return Conflict;
                }
                if (matches!(cmd.order, Propose { .. })
                    && (t.status != Status::Draft || g != t.author))
                    || (matches!(cmd.order, Approve { .. }) && t.status != Proposed)
                {
                    return Unauthorized;
                }
                if !self.valid_terms(w, c, &t.terms) {
                    return InvalidOrder;
                }
                sign(&mut self.treaties[i]);
            }
            Reject { revision } => {
                let Some(i) = get(revision) else {
                    return Unauthorized;
                };
                let t = &mut self.treaties[i];
                if t.status != Proposed && !(t.status == Status::Draft && t.author == g) {
                    return Unauthorized;
                }
                t.close(Rejected, now, Some(g.slot));
            }
            Declare { .. } | Join { .. } | Surrender { .. } | Exit { .. } => {
                let mut probe = self.clone();
                let decision = probe.execute(w, c, g, &cmd.order, now + 1);
                if decision != Applied {
                    return decision;
                }
                if self
                    .decisions
                    .iter()
                    .any(|d| d.applied.is_none() && d.government == g)
                {
                    return Busy;
                }
                self.decisions.push(ForeignDecision {
                    seat,
                    government: g,
                    request: cmd.request,
                    effective: now + 1,
                    applied: None,
                });
            }
        }
        Applied
    }
    fn execute(
        &mut self,
        w: &State,
        c: &Validated,
        g: GovernmentId,
        order: &DiplomaticOrder,
        tick: u64,
    ) -> Decision {
        use Decision::*;
        use DiplomaticOrder::*;
        match order {
            Declare {
                target,
                goal,
                areas,
                breach,
            } => {
                if self.current().is_some() {
                    return Busy;
                }
                if !w.live(*target)
                    || target.slot == g.slot
                    || !goal_valid(goal)
                    || !zones_valid(c, areas)
                {
                    return InvalidOrder;
                }
                let blockers = self.prohibited(g.slot, target.slot);
                if !*breach && !blockers.is_empty() {
                    return Unauthorized;
                }
                for i in blockers {
                    self.treaties[i].close(Status::Breached, tick, Some(g.slot))
                }
                self.wars.push(Self::war(
                    self.wars.len() as u64 + 1,
                    g,
                    *target,
                    goal.clone(),
                    areas.clone(),
                    tick,
                ));
            }
            Join {
                war,
                ally,
                goal,
                breach,
            } => {
                let Some(r) = self.current().filter(|r| r.id == *war && r.fighting()) else {
                    return InvalidOrder;
                };
                let Some(side) = r.side(ally.slot) else {
                    return InvalidOrder;
                };
                if !w.live(*ally) || r.side(g.slot).is_some() || !goal_valid(goal) {
                    return InvalidOrder;
                }
                let invited = self.treaties.iter().any(|t| {
                    t.status == Status::Active
                        && t.party(ally.slot)
                        && t.party(g.slot)
                        && t.terms.clauses.iter().any(|x| match x {
                            Clause::Alliance => true,
                            Clause::Guarantee {
                                protector,
                                protected,
                            } => *protector == g.slot && *protected == ally.slot,
                            _ => false,
                        })
                });
                if !invited {
                    return Unauthorized;
                }
                let blockers = r
                    .members
                    .iter()
                    .filter(|m| m.side as usize != side)
                    .flat_map(|m| self.prohibited(g.slot, m.government.slot))
                    .collect::<BTreeSet<_>>();
                if !*breach && !blockers.is_empty() {
                    return Unauthorized;
                }
                for i in blockers {
                    self.treaties[i].close(Status::Breached, tick, Some(g.slot))
                }
                self.wars.last_mut().unwrap().members.push(Belligerent {
                    government: g,
                    side: side as u8,
                    joined: tick,
                    goal: goal.clone(),
                });
            }
            Surrender { war } => {
                let Some(r) = self.wars.last_mut().filter(|r| {
                    r.id == *war
                        && r.peace.is_none()
                        && r.surrendered.is_none()
                        && r.side(g.slot).is_some()
                }) else {
                    return Unauthorized;
                };
                r.surrendered = Some(g.slot);
                r.status = WarStatus::Surrender;
            }
            Exit { revision, breach } => {
                let Some(t) = self.treaties.iter_mut().find(|t| {
                    t.revision == *revision && t.party(g.slot) && t.status == Status::Active
                }) else {
                    return Unauthorized;
                };
                if !*breach
                    && t.terms.clauses.iter().any(|x| {
                        matches!(
                            x,
                            Clause::Neutrality
                                | Clause::NonAggression
                                | Clause::Ceasefire { .. }
                                | Clause::Payment { .. }
                                | Clause::Peace { .. }
                        )
                    })
                {
                    return Unauthorized;
                }
                t.close(
                    if *breach {
                        Status::Breached
                    } else {
                        Status::Terminated
                    },
                    tick,
                    Some(g.slot),
                );
            }
            _ => return InvalidOrder,
        }
        Applied
    }
}
impl State {
    pub(super) fn licensed(permissions: Option<&Diplomacy>, c: &Validated, key: &str) -> bool {
        permissions.is_none_or(|d| {
            !c.diplomacy().unwrap().require_licenses
                || d.grants()
                    .any(|x| matches!(x,Clause::License{agreement} if agreement==key))
        })
    }
    pub(super) fn diplomatic_conflict(&self, s: SeatId, id: u64) -> bool {
        self.diplomacy
            .as_ref()
            .and_then(|d| d.history.get(s.0 as usize))
            .is_some_and(|h| h.contains_key(&id))
    }
    pub(super) fn apply_diplomacy(
        &mut self,
        c: &Validated,
        s: SeatId,
        cmd: SetDiplomacy,
    ) -> Result<Receipt> {
        use Decision::*;
        let reply = |decision| Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision,
        };
        let i = s.0 as usize;
        let Some(actor) = self.seats.get(i) else {
            return Ok(reply(Unauthorized));
        };
        if cmd.request == 0 {
            return Ok(reply(InvalidRequest));
        }
        if self.other_request(s, cmd.request)
            || self.army_conflict(s, cmd.request)
            || self.tech_conflict(s, cmd.request)
            || self.joint_conflict(s, cmd.request)
        {
            return Ok(reply(Conflict));
        }
        let mut d = self.diplomacy.take().ok_or("diplomacy not enabled")?;
        let r = if let Some((prior, r)) = d.history[i].get(&cmd.request) {
            if prior == &cmd { *r } else { reply(Conflict) }
        } else {
            let decision = if !self.live(cmd.government) {
                StaleGovernment
            } else if actor.government != cmd.government || !self.admin.choices[i].is_empty() {
                Unauthorized
            } else if self.next_tick + 1 >= u64::from(c.scenario().days) * 24 {
                TooLate
            } else {
                d.issue(self, c, s, &cmd)
            };
            let r = reply(decision);
            d.history[i].insert(cmd.request, (cmd, r));
            r
        };
        self.diplomacy = Some(d);
        Ok(r)
    }
    pub(super) fn diplomatic_transition(&mut self, change: &Transition) {
        let Some(d) = &mut self.diplomacy else { return };
        if let Transition::Partition { from, .. } | Transition::Split { from, .. } = change {
            for t in &d.treaties {
                if t.party(from.slot)
                    && t.terms
                        .clauses
                        .iter()
                        .any(|x| matches!(x, Clause::Command { .. }))
                {
                    d.suspended.insert(t.revision);
                }
            }
        }
    }
    pub(super) fn diplomatic_boundary(&mut self, c: &Validated) -> Result<()> {
        let Some(mut d) = self.diplomacy.take() else {
            return Ok(());
        };
        d.boundary(self, c)?;
        self.diplomacy = Some(d);
        let mut a = self.army.take().unwrap();
        a.diplomatic_orders(self, c);
        self.army = Some(a);
        Ok(())
    }
}
impl Engine {
    pub fn step_diplomacy(&mut self, s: SeatId, cmd: SetDiplomacy) -> Result<Receipt> {
        self.single(s, Intent::Diplomacy(cmd))
    }
    pub fn step_diplomacy_batch(
        &mut self,
        orders: &[(SeatId, SetDiplomacy)],
        mode: crate::Execution,
    ) -> Result<Vec<Receipt>> {
        let batch = orders
            .iter()
            .map(|(s, c)| (*s, Intent::Diplomacy(c.clone())))
            .collect::<Vec<_>>();
        self.step_batch(&batch, mode)
    }
    pub fn preview_diplomacy(&self, s: SeatId, order: DiplomaticOrder) -> Result<Decision> {
        let mut w = self.preview_boundary()?.ok_or("diplomacy not enabled")?;
        let cmd = SetDiplomacy {
            government: self.view(s)?.government,
            request: self.next_request(s)?,
            order,
        };
        Ok(w.apply_diplomacy(&self.content, s, cmd)?.decision)
    }
    pub fn diplomacy_view(&self, s: SeatId) -> Result<Option<DiplomacyView>> {
        let w = &self.state;
        let Some(d) = &w.diplomacy else {
            return Ok(None);
        };
        let government = w.seats.get(s.0 as usize).ok_or("unknown seat")?.government;
        let slot = government.slot;
        let treaties = d.visible(slot).cloned().collect::<Vec<_>>();
        let allows = |revision: u64| {
            treaties
                .iter()
                .any(|t| t.revision == revision && t.party(slot))
        };
        let mut relations = vec![];
        for (i, g) in w.governments.iter().enumerate() {
            let other = i as u32;
            if other == slot {
                continue;
            }
            let mut relation = Relation {
                government: GovernmentId {
                    slot: other,
                    generation: g.generation,
                },
                country: g.country,
                opposed: d.current().is_some_and(|r| r.opposing(slot, other)),
                recognized: false,
                agreements: vec![],
                guarantees: vec![],
                breaches: 0,
            };
            for t in treaties.iter().filter(|t| t.party(slot) && t.party(other)) {
                if t.status == Status::Active {
                    relation.agreements.push(t.revision);
                    relation.recognized|=t.terms.clauses.iter().any(|x|matches!(x,Clause::Recognition{recognizer,subject} if *recognizer==slot&&*subject==other));
                    if t.terms.clauses.iter().any(|x|matches!(x,Clause::Guarantee{protected,protector} if *protected==slot&&*protector==other)){
                        relation.guarantees.push(t.revision);
                    }
                } else if t.status == Status::Breached && t.responsible == Some(other) {
                    relation.breaches += 1
                }
            }
            relations.push(relation);
        }
        Ok(Some(DiplomacyView {
            government,
            relations,
            wars: d.wars.clone(),
            negotiating: treaties
                .iter()
                .filter(|t| matches!(t.status, Status::Proposed | Status::Approved))
                .flat_map(|t| {
                    t.terms.clauses.iter().filter_map(|x| match x {
                        Clause::Peace { war, .. } | Clause::Ceasefire { war, .. } => Some(*war),
                        _ => None,
                    })
                })
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            debts: d
                .debts
                .iter()
                .filter(|x| allows(x.revision))
                .cloned()
                .collect(),
            payments: d
                .payments
                .iter()
                .filter(|x| allows(x.revision))
                .cloned()
                .collect(),
            withdrawals: d
                .withdrawals
                .iter()
                .filter(|x| x.owner == slot)
                .cloned()
                .collect(),
            suspended_commands: d
                .suspended
                .iter()
                .filter(|k| allows(**k))
                .copied()
                .collect(),
            decisions: d
                .decisions
                .iter()
                .filter(|x| x.government.slot == slot)
                .cloned()
                .collect(),
            treaties,
        }))
    }
}
impl Diplomacy {
    pub(super) fn grounded(&self, slot: u32) -> bool {
        self.current().is_some_and(|r| r.surrendered == Some(slot))
    }
    pub(super) fn withdrawal(&self, i: usize) -> Option<&Withdrawal> {
        self.withdrawals.iter().find(|v| v.unit.0 as usize == i)
    }
    pub(super) fn delegated(&self, unit: UnitId, owner: u32, actor: u32) -> bool {
        self.grants().any(|x|matches!(x,Clause::Command{owner:o,ally,unit:u} if *o==owner&&*ally==actor&&*u==unit))
    }
    pub(super) fn access(&self, host: u32, guest: u32, i: usize, base: bool) -> bool {
        self.grants().any(|x| match x {
            Clause::Base {
                host: h,
                guest: g,
                region,
            }
            | Clause::Passage {
                host: h,
                guest: g,
                region,
            } => {
                *h == host
                    && *g == guest
                    && region.0 as usize == i
                    && base == matches!(x, Clause::Base { .. })
            }
            _ => false,
        })
    }
    pub(super) fn holder(&self, key: &str, default: u32, supplier: bool) -> u32 {
        self.treaties
            .iter()
            .filter(|t| t.enacted())
            .flat_map(|t| &t.terms.clauses)
            .filter_map(|x| match x {
                Clause::Freight {
                    contract,
                    action: FreightAction::TransferSupplier(k),
                } if supplier && contract == key => Some(*k),
                Clause::Freight {
                    contract,
                    action: FreightAction::TransferRecipient(k),
                } if !supplier && contract == key => Some(*k),
                _ => None,
            })
            .next_back()
            .unwrap_or(default)
    }
}
impl Treaty {
    fn enacted(&self) -> bool {
        self.effective.is_some()
            && matches!(
                self.status,
                Status::Active | Status::Terminated | Status::Completed | Status::Breached
            )
    }
}
