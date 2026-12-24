//! Opt in to government decisions in place of the exercise timetable.
use super::{Result, Validated, json_file, map::Compiled};
use serde::{Deserialize, Serialize};
use std::path::Path;

record!(DiplomacyBook {
    opening_goal: Option<String>,
    require_licenses: bool,
    require_transit: bool
});

impl DiplomacyBook {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
    pub(super) fn check(&self, c: &Validated) -> Result<()> {
        if c.battle().is_none()
            || self
                .opening_goal
                .as_ref()
                .is_some_and(|s| s.trim().is_empty() || s.len() > 256)
        {
            return Err("diplomacy needs a theater and a valid opening objective".into());
        }
        Ok(())
    }
}
impl Validated {
    pub fn diplomacy(&self) -> Option<&DiplomacyBook> {
        self.diplomacy.as_ref()
    }
    pub fn with_diplomacy(mut self, book: DiplomacyBook) -> Result<Self> {
        self.diplomacy = Some(book);
        self.revalidate()
    }
}
impl Compiled {
    pub fn with_diplomacy(mut self, book: DiplomacyBook) -> Result<Self> {
        self.opening = self.opening.with_diplomacy(book)?;
        self.atlas.signature.scenario = self.opening.digest();
        self.report.signature = self.atlas.signature.clone();
        Ok(self)
    }
}
