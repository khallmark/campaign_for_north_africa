//! Read only typed public observations. Detector candidates, unfinished lines,
//! point labels and nearby route artwork cannot establish a crossing.
use super::{geometry, points, quantity, BTreeMap, Direction, Game, HexId};
use cna_map::{
    hex::HexsideId,
    model::{model, Coverage},
    terrain::{HexsideFeature as Feature, Observation, Terrain},
};
use std::sync::OnceLock;

#[derive(Default)]
struct Surveys {
    // None is an explicit conflict or unresolved observation, not Clear.
    ground: BTreeMap<HexId, Option<Terrain>>,
    sides: BTreeMap<HexsideId, Vec<Option<Feature>>>,
}

fn typed<T: Copy>(observation: &Observation<T>) -> Option<T> {
    match observation {
        Observation::Reviewed { value } | Observation::Provisional { value } => Some(*value),
        Observation::Unresolved { .. } | Observation::Fixture { .. } => None,
    }
}

fn surveys() -> &'static Surveys {
    static INDEX: OnceLock<Surveys> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = Surveys::default();
        for survey in &model().surveys {
            match &survey.coverage {
                Coverage::Terrain { hexes, observation } => {
                    let terrain = typed(observation);
                    for &hex in hexes {
                        let entry = index.ground.entry(hex).or_insert(terrain);
                        if *entry != terrain {
                            *entry = None;
                        }
                    }
                }
                Coverage::Hexside {
                    sides, observation, ..
                } => {
                    for &side in sides {
                        let features = index.sides.entry(side).or_default();
                        let feature = typed(observation);
                        if !features.contains(&feature) {
                            features.push(feature);
                        }
                    }
                }
                Coverage::Point { .. } => {}
            }
        }
        index
    })
}

// §8.37, TEC.png. Costs are half CP; use the corrected track note 8,
// including the crossing surcharge (§8.41), not a flat 1 CP per hex.
fn base_cost(
    terrain: Terrain,
    sides: &[Option<Feature>],
    motor: bool,
) -> Result<u32, &'static str> {
    let road = sides.contains(&Some(Feature::Road));
    let track = sides.contains(&Some(Feature::Track));
    if sides.contains(&None) || (road && track) {
        return Err("Unresolved crossing or construction; verify on the board.");
    }
    if sides.iter().flatten().any(|feature| {
        !matches!(
            feature,
            Feature::Road | Feature::Track | Feature::Railroad | Feature::Wadi
        )
    }) {
        return Err("Special crossing requires adjudication.");
    }
    if road {
        return Ok(if motor { 1 } else { 2 });
    }
    // Printed whole-CP columns in TEC order: non-motorized, motorized.
    let entry = match terrain {
        Terrain::Clear | Terrain::Gravel => [2, 2],
        Terrain::SaltMarsh if motor && !track => {
            return Err("§8.44: check vehicle eligibility for salt marsh.")
        }
        Terrain::SaltMarsh => [3, 2],
        Terrain::HeavyVegetation => [3, 3],
        Terrain::Rough | Terrain::Desert => [3, 4],
        Terrain::Mountain => [4, 6],
        Terrain::Delta => [2, 4],
        Terrain::Swamp => return Err("Swamp requires a road or adjudicated rail movement."),
        _ => return Err("Special terrain requires adjudication."),
    };
    let crossing = if sides.contains(&Some(Feature::Wadi)) {
        [1, 4]
    } else {
        [0, 0]
    };
    let column = usize::from(motor);
    Ok((entry[column] + crossing[column]) * if track { 1 } else { 2 })
}

impl Game {
    pub(super) fn map_step(
        &self,
        from: HexId,
        to: HexId,
        cpa: u16,
    ) -> (String, Result<u32, &'static str>) {
        let side = Direction::ALL
            .into_iter()
            .find(|&d| from.neighbor(d) == Some(to))
            .and_then(|d| HexsideId::new(from, d));
        let Some(side) = side.filter(|_| {
            from.section() == to.section()
                && geometry::contains_hex(from)
                && geometry::contains_hex(to)
        }) else {
            return (
                "Unmapped step".into(),
                Err("§8.13: enter consecutive mapped hexes in one section."),
            );
        };
        let index = surveys();
        let terrain = index.ground.get(&to).copied().flatten();
        let features = index.sides.get(&side).map_or(&[][..], Vec::as_slice);
        let mut label = terrain
            .map_or("Unknown or conflicting terrain", Terrain::row_name)
            .to_owned();
        if features.is_empty() {
            label.push_str(" · side unknown, terrain only");
        }
        for &feature in features.iter().flatten() {
            label.push_str(" · ");
            label.push_str(
                if side.hex() == from {
                    feature
                } else {
                    feature.reversed()
                }
                .row_name(),
            );
        }
        let Some(terrain) = terrain else {
            return (
                label,
                Err("No unique terrain observation; check the board."),
            );
        };
        if [from, to].iter().any(|hex| {
            model()
                .examinations
                .get(hex)
                .is_none_or(|e| e.surface != "land")
        }) {
            return (
                label,
                Err("Water, coastal or unknown surface; check the board."),
            );
        }
        if features.contains(&Some(Feature::Wadi))
            && self
                .weather
                .as_ref()
                .is_some_and(|w| !w.construction_allowed(to.section()))
        {
            return (
                label,
                Err("§8.41: adjudicate storm wadi crossings with Move."),
            );
        }
        if cpa == 0 {
            return (label, Err("Enter printed CPA."));
        }
        if cpa > 10
            && index.ground.get(&from) == Some(&Some(Terrain::SaltMarsh))
            && !features.contains(&Some(Feature::Track))
            && !features.contains(&Some(Feature::Road))
        {
            return (
                label,
                Err("§8.44: check vehicle eligibility to leave salt marsh."),
            );
        }
        let cost = base_cost(terrain, features, cpa > 10).and_then(|n| self.adjusted_step(to, n));
        (label, cost)
    }

    pub fn map_step_summary(&self, from: HexId, to: HexId, cpa: u16) -> String {
        let (label, cost) = self.map_step(from, to, cpa);
        match cost {
            Ok(n) => format!("{to}: {label} · {} CP", quantity(points(n))),
            Err(reason) => format!("{to}: {label} · Unresolved: {reason}"),
        }
    }
}
