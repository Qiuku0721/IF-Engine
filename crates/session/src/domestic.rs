use super::*;
pub use game_protocol::StrategyOrder;
#[cfg(test)]
use game_sim::hourly::EngineeringOrder;
use game_sim::hourly::View;

impl MapHost {
    pub fn domestic(&self) -> Result<View> {
        self.engine.local()?.view(self.seat)
    }

    pub fn definitions(&self) -> &Validated {
        &self.content
    }

    /// Only commit accepted orders. A rejected click must not spend a campaign hour.
    pub fn govern(&mut self, action: StrategyOrder) -> Result<Decision> {
        let v = self.domestic()?;
        if let StrategyOrder::Side(i) = action {
            let id = *v.authority.choices.get(i).ok_or("unknown government")?;
            self.engine.direct()?.choose_side(self.seat, id)?;
            return Ok(Decision::Applied);
        }
        let intent = action.intent(v.government, self.engine.local()?.next_request(self.seat)?)?;
        let mut trial = self.engine.local()?.clone();
        let decision =
            trial.step_batch(&[(self.seat, intent)], game_sim::Execution::Serial)?[0].decision;
        if decision == Decision::Applied {
            *self.engine.direct()? = trial;
        }
        Ok(decision)
    }
}
#[test]
fn domestic_orders_commit_only_on_acceptance() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let mut host = MapHost::for_strategy(
        game_content::load_packs(&[root.join("base"), root.join("sample.engineering")]).unwrap(),
    )
    .unwrap();
    let before = host.domestic().unwrap();
    assert_ne!(
        host.govern(StrategyOrder::Repair(RegionId(0), 10001))
            .unwrap(),
        Decision::Applied
    );
    assert_eq!(before, host.domestic().unwrap());
    assert_eq!(
        host.govern(StrategyOrder::Works(EngineeringOrder::Start(
            crate::ProjectId(3)
        )))
        .unwrap(),
        Decision::Applied
    );
    let v = host.domestic().unwrap();
    assert_eq!(v.next_tick, 1);
    assert_ne!(
        v.engineering
            .unwrap()
            .projects
            .iter()
            .find(|p| p.id.0 == 3)
            .unwrap()
            .stage,
        crate::ProjectStage::Queued
    );
}
