use super::*;
use game_protocol::digest;
use serde_json::{Value, to_value};

fn value(v: impl Serialize) -> Result<Value> {
    to_value(v).map_err(|e| e.to_string())
}

impl Room {
    /// Each peer retains only its own last filtered image. A stale acknowledgment
    /// falls back to a complete replacement, regardless of skipped game hours.
    pub fn frame(
        &self,
        id: u64,
        now: u64,
        previous: &mut Cache,
        ack: Option<&Stamp>,
    ) -> Result<Frame> {
        let i = self.actor(id)?;
        let seat = self.members[i].seat;
        let mut v = self.engine.view(seat)?;
        let mut data = Records::new();
        for region in std::mem::take(&mut v.regions) {
            let country = self.engine.controller_country(region.id)?;
            let key = format!("region/{}", region.name);
            let mut row = value(region)?;
            row["controller_country"] = value(country)?;
            data.insert(key, row);
        }
        for order in self.orders.iter().filter(|o| o.actor == i) {
            data.insert(
                format!("ticket/{}", order.ticket.request),
                value(&order.ticket)?,
            );
        }
        data.insert("room".into(), self.lobby(now));
        data.insert("country".into(), value(&self.members[i].name)?);
        data.insert("next_request".into(), value(self.next(i)?)?);
        data.insert("decisions".into(), value(self.engine.decisions(seat)?)?);
        data.insert("ai".into(), value(self.engine.ai_view(seat)?)?);
        data.insert(
            "technology".into(),
            value(self.engine.technology_view(seat)?)?,
        );
        data.insert("joint".into(), value(self.engine.joint_view(seat)?)?);
        data.insert(
            "diplomacy".into(),
            value(self.engine.diplomacy_view(seat)?)?,
        );
        if let Some(mut army) = self.engine.army_view(seat)? {
            for unit in std::mem::take(&mut army.units) {
                data.insert(format!("unit/{}", unit.key), value(unit)?);
            }
            data.insert("army".into(), value(army)?);
        }
        let government = v.government;
        let revision = v.authority.generation;
        data.insert("state".into(), value(v)?);
        let target = Stamp {
            epoch: self.epoch.clone(),
            connection: id,
            seat,
            government,
            revision,
            version: self.version,
            as_of_ms: now,
            digest: digest(&data)?,
        };
        let base = ack
            .filter(|a| previous.stamp.as_ref() == Some(*a) && target.same_stream(a))
            .cloned();
        let (changed, removed) = if base.is_some() {
            (
                data.iter()
                    .filter(|(k, v)| previous.data.get(*k) != Some(*v))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
                previous
                    .data
                    .keys()
                    .filter(|k| !data.contains_key(*k))
                    .cloned()
                    .collect(),
            )
        } else {
            (data.clone(), vec![])
        };
        *previous = Cache {
            stamp: Some(target.clone()),
            data,
        };
        Ok(Frame {
            base,
            target,
            changed,
            removed,
        })
    }
}
