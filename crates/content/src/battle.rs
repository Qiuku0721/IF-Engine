//! One declared bilateral exercise. Allegiance is bound to founding government
//! slots. A partition never silently signs up a third government.
use super::{Result, Validated, army::ArmyPack, json_file, map::Compiled};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

pub type Stores = [u64; 3]; // rations, expendables, fuel
record!(Loadout {
    fire: u32,
    defense: u32,
    idle: Stores,
    travel: Stores,
    fight: Stores,
    carry: Stores
});
record!(Ground {
    capacity: u32,
    fire_bp: u16,
    defense_bp: u16
});
record!(BattleBook{
    date:String,sides:[String;2],start_tick:u64,end_tick:u64,profiles:BTreeMap<String,Loadout>,
    ground:BTreeMap<String,Ground>,depots:BTreeMap<String,[u64;2]>,
    delivery_limit:u32,occupation_output_bp:u16
});
record!(BattlePack {
    roster: ArmyPack,
    rules: BattleBook
});
impl BattlePack {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
}
impl Compiled {
    pub fn with_battle(self, pack: BattlePack) -> Result<Self> {
        let mut m = self.with_army(pack.roster)?;
        m.opening.battle = Some(pack.rules);
        m.opening = m.opening.revalidate()?;
        m.atlas.signature.scenario = m.opening.digest();
        m.report.signature = m.atlas.signature.clone();
        Ok(m)
    }
}
impl BattleBook {
    pub(super) fn check(&self, c: &Validated) -> Result<()> {
        let b = c.army().ok_or("battle requires army")?;
        let g = c.geography().ok_or("battle requires map")?;
        let s = c.scenario();
        if s.start != self.date
            || self.sides[0] == self.sides[1]
            || self.sides.iter().any(|k| !s.countries.contains(k))
            || self.start_tick >= self.end_tick
            || self.end_tick > u64::from(s.days) * 24
            || self.occupation_output_bp > 10000
            || self.delivery_limit == 0
            || self.delivery_limit > 1_000_000
            || !self.profiles.keys().eq(b.templates.keys())
            || (s.resources.len() != 1 && c.technology().is_none())
        {
            return Err("invalid war parties, interval, profiles or supply rules".into());
        }
        for (id, p) in &self.profiles {
            if p.fire > 1_000_000
                || p.defense > 1_000_000
                || p.idle
                    .iter()
                    .chain(&p.travel)
                    .chain(&p.fight)
                    .chain(&p.carry)
                    .any(|&q| q > 1_000_000)
                || (b.templates[id].strength().1 == 0
                    && [p.idle, p.travel, p.fight].iter().any(|r| r[2] != 0))
            {
                return Err(format!("invalid combat profile {id}"));
            }
        }
        if g.terrain.values().any(|k| !self.ground.contains_key(k))
            || self.ground.values().any(|t| {
                !(1..=1_000_000).contains(&t.capacity) || t.fire_bp > 20000 || t.defense_bp > 20000
            })
        {
            return Err("missing or invalid battlefield terrain".into());
        }
        for (k, d) in &self.depots {
            if !g.land.contains(k) || d.iter().any(|&n| n > 1_000_000_000) {
                return Err(format!("invalid depot {k}"));
            }
        }
        for r in &b.roads {
            if b.roads
                .iter()
                .any(|v| v.from == r.to && v.to == r.from && v.km != r.km)
            {
                return Err("opposite road distances disagree".into());
            }
        }
        Ok(())
    }
}
