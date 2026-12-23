//! SC21 pp. 14–15 (§64.7). Players attest supply routes, occupation and ledger
//! eligibility; the engine owns timing, points, thresholds and the final result.
use super::{side_name, Game, Side};
use serde::{Deserialize, Serialize};

pub const OBJECTIVES: [(&str, i64, i64); 10] = [
    ("Mersa Matruh", 100, 10),
    ("Sidi Barrani", 50, 10),
    ("Siwa", 20, 10),
    ("Jalo", 10, 20),
    ("Giarabub", 15, 10),
    ("Bardia", 100, 50),
    ("Sollum", 25, 10),
    ("Tobruk", 200, 100),
    ("Derna", 25, 50),
    ("Benghazi", 75, 100),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scorecard {
    pub occupation: [Option<Side>; OBJECTIVES.len()],
    pub axis_replacements: u32,
    pub commonwealth_replacements: u32,
    /// Weeks absent per eligible battalion, in the order of the players' ledger.
    pub withdrawals: Vec<u8>,
    pub returns: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Claim {
    Delta {
        longest_route: u32,
    },
    AxisCutOff {
        shortest_route: Option<u32>,
    },
    Points(Scorecard),
    Italy {
        occupation: Vec<Option<Side>>,
        isolated: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResultSummary {
    pub winner: Option<Side>,
    pub title: String,
    pub detail: String,
}

fn vp(half_points: i64) -> String {
    format!(
        "{}{}{}",
        if half_points < 0 { "-" } else { "" },
        half_points.abs() / 2,
        if half_points % 2 == 0 { "" } else { ".5" }
    )
}

impl Scorecard {
    fn resolve(&self) -> Result<ResultSummary, &'static str> {
        if self.withdrawals.len() > 2000
            || self.withdrawals.iter().any(|&w| w > 111)
            || self.returns as usize > self.withdrawals.len()
        {
            return Err("Check the withdrawal ledger: at most 111 weeks per unit and one return per listed withdrawal.");
        }
        let mut axis = 0;
        let mut commonwealth = 0;
        for (owner, (_, a, c)) in self.occupation.iter().zip(OBJECTIVES) {
            match owner {
                Some(Side::Axis) => axis += a,
                Some(Side::Commonwealth) => commonwealth += c,
                None => (),
            }
        }
        // Count in halves to preserve both inclusive ratio boundaries exactly.
        let withdrawal = self
            .withdrawals
            .iter()
            .map(|&w| i64::from(w.min(6)))
            .sum::<i64>()
            - 4 * i64::from(self.returns);
        let a = 2 * (axis + i64::from(self.axis_replacements));
        let c = 2 * (commonwealth + i64::from(self.commonwealth_replacements)) + withdrawal;
        let winner = match a.cmp(&c) {
            std::cmp::Ordering::Greater => Some(Side::Axis),
            std::cmp::Ordering::Less => Some(Side::Commonwealth),
            std::cmp::Ordering::Equal => None,
        };
        let title = if let Some(side) = winner {
            let high = a.max(c);
            let low = a.min(c);
            let level = if high * 2 <= low * 3 {
                "marginal"
            } else if high * 2 <= low * 5 {
                "decisive"
            } else {
                "smashing"
            };
            format!("{} {level} victory", side_name(side))
        } else {
            "Draw".into()
        };
        Ok(ResultSummary { winner, title, detail: format!("Axis {} VP · Commonwealth {} VP. Occupation {axis} / {commonwealth}, replacements {} / {}, Commonwealth withdrawals {} net.", vp(a), vp(c), self.axis_replacements, self.commonwealth_replacements, vp(withdrawal)) })
    }
}

impl Game {
    pub fn finished(&self) -> bool {
        self.winner.is_some() || self.result.is_some()
    }

    pub fn ready_to_score(&self) -> bool {
        !self.finished()
            && self.awaiting_stage
            && self.calendar.operations_stage() == 3
            && self.calendar.game_turn() == self.scenario().map_or(111, |s| s.last_turn())
    }

    pub fn delta_eligible(&self) -> bool {
        let start = self.save.setup.calendar;
        self.scenario().is_none()
            && self.awaiting_stage
            && self.calendar.operations_stage() == 3
            && (start.game_turn() < self.calendar.game_turn() || start.operations_stage() == 1)
    }

    pub(super) fn resolve(&self, claim: &Claim) -> Result<ResultSummary, &'static str> {
        if let Some(scenario) = self.scenario() {
            let Claim::Italy {
                occupation,
                isolated,
            } = claim
            else {
                return Err("Use the Italian scenario objectives, not campaign victory.");
            };
            if !self.ready_to_score() {
                return Err("Complete both portions of the last scenario stage first.");
            }
            return scenario.resolve(occupation, *isolated);
        }
        match claim {
            Claim::Italy { .. } => Err("This game is not an Italian scenario."),
            Claim::Delta { longest_route } if self.delta_eligible() && *longest_route <= 90 => Ok(ResultSummary {
                winner: Some(Side::Axis), title: "Axis victory".into(), detail: format!("§64.71 · Alexandria and Cairo held for one full turn. Longest supply route: {longest_route} truck MP.")
            }),
            Claim::Delta { .. } => Err("Complete a full Game-Turn with all Delta routes at or below 90 truck MP."),
            Claim::AxisCutOff { .. } if self.calendar.game_turn() < 35 => Err("Axis supply isolation applies from turn 35."),
            Claim::AxisCutOff { shortest_route: Some(0..=60) } => Err("An Axis combat unit is within 60 truck MP. Continue play."),
            Claim::AxisCutOff { shortest_route } => Ok(ResultSummary {
                winner: Some(Side::Commonwealth), title: "Commonwealth victory".into(),
                detail: shortest_route.map_or_else(|| "§64.72 · No Axis combat unit has a supply route.".into(), |n| format!("§64.72 · Shortest Axis combat supply route: {n} truck MP.")),
            }),
            Claim::Points(card) if self.ready_to_score() => card.resolve(),
            Claim::Points(_) => Err("Finish both portions of turn 111, stage 3 before scoring."),
        }
    }
}
