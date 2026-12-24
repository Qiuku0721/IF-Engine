//! A pack supplies political and economic data, never coordinates or map features.
use crate::{
    Cell, Lane, Result, Unit,
    map::{Crossing, Evidence, Feature, Geometry, Kind, Period, Place, Source, Style},
};
use serde::Deserialize;
use std::collections::{BTreeMap as Table, BTreeSet as Set};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Earth {
    format: u32,
    version: String,
    projection: String,
    size: [u32; 2],
    wrap_x: bool,
    features: Vec<Feature>,
    geometry: Geometry,
    exclude: Vec<[String; 2]>,
    crossings: Vec<Crossing>,
    anchors: Vec<Anchor>,
    sources: Table<String, Evidence>,
    cartographic_notes: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    id: String,
    region: String,
    anchor: [u32; 2],
    port: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Opening {
    days: u32,
    countries: Vec<String>,
    admins: Vec<String>,
    resources: Vec<String>,
    #[serde(default)]
    fallback: Option<Assignment>,
    #[serde(default)]
    zones: Vec<Zone>,
    style: Style,
    #[serde(default)]
    places: Table<String, PlaceText>,
    #[serde(default)]
    cells: Vec<Cell>,
    #[serde(default)]
    lanes: Vec<Lane>,
    #[serde(default)]
    units: Vec<Unit>,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct PlaceText {
    priority: u8,
    aliases: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    owner: String,
    controller: Option<String>,
    administration: String,
    #[serde(default)]
    claims: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Zone {
    regions: Vec<String>,
    owner: String,
    controller: Option<String>,
    administration: String,
    #[serde(default)]
    claims: Vec<String>,
}

impl Opening {
    pub(super) fn legacy() -> Result<Self> {
        serde_json::from_str(include_str!("../../world/legacy-opening.json"))
            .map_err(|e| e.to_string())
    }

    pub(super) fn bind(mut self, date: &str, origin: Option<&str>) -> Result<Source> {
        let mut base: Earth = serde_json::from_str(include_str!("../../world/earth.json"))
            .map_err(|e| e.to_string())?;
        let source = if let Some(file) = origin {
            base.sources.insert(
                "opening".into(),
                Evidence {
                    reference: "Pack opening".into(),
                    locator: file.into(),
                    license: "see pack".into(),
                    precision: "region".into(),
                    confidence: "scenario".into(),
                    review: "draft".into(),
                },
            );
            "opening"
        } else {
            "ne"
        };
        let land: Set<_> = base
            .features
            .iter()
            .filter(|f| f.kind == Kind::Land)
            .map(|f| f.id.as_str())
            .collect();
        let mut known: Set<_> = base.features.iter().map(|f| f.id.as_str()).collect();
        known.extend(base.anchors.iter().map(|a| a.id.as_str()));
        for id in self
            .countries
            .iter()
            .chain(&self.admins)
            .chain(&self.resources)
        {
            if !super::valid_key(id) || !known.insert(id.as_str()) {
                return Err(format!("invalid or duplicate opening key {id}"));
            }
        }
        for (id, label) in &self.style.labels {
            if !known.contains(id.as_str()) || label.trim().is_empty() {
                return Err(format!("invalid opening label {id}"));
            }
        }
        for id in self.style.colors.keys().chain(self.style.flags.keys()) {
            if !self.countries.contains(id) {
                return Err(format!("unknown country for color or flag {id}"));
            }
        }
        for id in &self.countries {
            if !self.style.labels.contains_key(id) || !self.style.colors.contains_key(id) {
                return Err(format!("country {id} needs a label and color"));
            }
        }
        let period = |a: Assignment| -> Result<Period> {
            if !self.admins.contains(&a.administration) {
                return Err(format!("unknown administration {}", a.administration));
            }
            let controller = a.controller.unwrap_or_else(|| a.owner.clone());
            for id in [&a.owner, &controller].into_iter().chain(&a.claims) {
                if !self.countries.contains(id) {
                    return Err(format!("unknown opening country {id}"));
                }
            }
            if a.claims.iter().collect::<Set<_>>().len() != a.claims.len() {
                return Err("duplicate claim".into());
            }
            Ok(Period {
                from: if origin.is_some() {
                    date.into()
                } else {
                    "0001-01-01".into()
                },
                until: "9999-12-31".into(),
                owner: a.owner,
                controller,
                administration: a.administration,
                claims: a.claims,
                source: source.into(),
            })
        };
        let mut history = Table::new();
        for (i, z) in self.zones.into_iter().enumerate() {
            if z.regions.is_empty() {
                return Err(format!("zones[{i}] has no regions"));
            }
            let row = period(Assignment {
                owner: z.owner,
                controller: z.controller,
                administration: z.administration,
                claims: z.claims,
            })
            .map_err(|e| format!("zones[{i}]: {e}"))?;
            for id in z.regions {
                if !land.contains(id.as_str())
                    || history.insert(id.clone(), vec![row.clone()]).is_some()
                {
                    return Err(format!("zones[{i}]: unknown or repeated land region {id}"));
                }
            }
        }
        let fallback = self.fallback.map(period).transpose()?;
        for id in land {
            if !history.contains_key(id) {
                let row = fallback.as_ref().ok_or_else(|| {
                    format!("missing opening for {id}, supply a zone or fallback")
                })?;
                history.insert(id.to_owned(), vec![row.clone()]);
            }
        }
        let mut places = Vec::new();
        for a in base.anchors {
            let info = self.places.remove(&a.region).unwrap_or_default();
            let name = self
                .style
                .labels
                .get(&a.id)
                .or_else(|| self.style.labels.get(&a.region))
                .unwrap_or(&a.region)
                .clone();
            places.push(Place {
                id: a.id,
                region: a.region,
                anchor: a.anchor,
                port: a.port,
                base: name,
                names: vec![],
                priority: info.priority,
                aliases: info.aliases,
                source: source.into(),
            });
        }
        if let Some(id) = self.places.keys().next() {
            return Err(format!("unknown place region {id}"));
        }
        Ok(Source {
            format: base.format,
            version: base.version,
            projection: base.projection,
            size: base.size,
            wrap_x: base.wrap_x,
            timezone: "UTC".into(),
            dates: vec![date.into()],
            features: base.features,
            geometry: base.geometry,
            exclude: base.exclude,
            crossings: base.crossings,
            countries: self.countries,
            admins: self.admins,
            history,
            places,
            sources: base.sources,
            cartographic_notes: base.cartographic_notes,
            style: self.style,
            days: self.days,
            resources: self.resources,
            cells: self.cells,
            lanes: self.lanes,
            units: Some(self.units),
        })
    }
}
