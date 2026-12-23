//! Single-hex infantry assaults (§15). Both sides commit one complete foot
//! counter. Mixed formations need player-directed allocation of raw losses.
mod chart;

use super::{
    march::{Route, Surface},
    Game, HexId, Side,
};
use cna_map::{
    geometry,
    hex::{Direction, MapSection},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Infantry {
    pub id: usize,
    pub toe: u16,
    pub rating: u16,
}

impl Infantry {
    fn raw(self) -> u64 {
        u64::from(self.toe) * u64::from(self.rating)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Defense {
    Fight,
    Uncommitted,
    Surrender,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub attacker: usize,
    pub defender: Infantry,
    pub origin: HexId,
    pub required: u8,
    pub percent: u8,
    pub overrun: bool,
    capture: u8,
    uncommitted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub pending: Option<Pending>,
    attacks: BTreeMap<HexId, usize>,
    engagements: BTreeSet<(usize, usize)>,
    retreat_halves: BTreeMap<usize, u32>,
}

impl State {
    pub fn retreat_cp(&self, id: usize) -> Option<crate::contract::route::Points> {
        self.retreat_halves
            .get(&id)
            .copied()
            .map(super::march::points)
    }
    pub fn engaged(&self, id: usize) -> bool {
        self.engagements.iter().any(|&(a, d)| a == id || d == id)
    }
    pub(super) fn disengage(&mut self, id: usize) {
        self.engagements.retain(|&(a, d)| a != id && d != id);
    }
    pub(super) fn started(&self) -> bool {
        !self.attacks.is_empty()
    }
    pub(super) fn end_segment(&mut self) {
        self.attacks.clear();
    }
}

fn adjacent(a: HexId, b: HexId) -> bool {
    a.section() == b.section() && Direction::ALL.iter().any(|&dir| a.neighbor(dir) == Some(b))
}

// Odd printed columns lie half a row west of their even neighbors.
fn distance(a: HexId, b: HexId) -> i16 {
    let axial = |h: HexId| i16::from(h.row()) - i16::from(h.col().div_ceil(2));
    let x = axial(a) - axial(b);
    let y = i16::from(a.col()) - i16::from(b.col());
    x.abs().max(y.abs()).max((x + y).abs())
}

impl Game {
    fn capture_percent(&mut self, check: bool) -> Result<u8, &'static str> {
        if !check {
            return Ok(0);
        }
        Ok([10, 25, 33, 50, 50, 75][usize::from(self.die()? - 1)])
    }

    fn infantry_losses(
        &mut self,
        unit: Infantry,
        percent: u8,
        round_up: bool,
        capture: u8,
    ) -> String {
        let lost = chart::losses(unit.toe, unit.rating, percent, round_up);
        let left = unit.toe - lost;
        let prisoners = (u32::from(lost) * u32::from(capture)).div_ceil(100);
        self.barrage.toe.insert(unit.id, left);
        if left == 0 {
            self.pieces
                .iter_mut()
                .find(|p| p.id == unit.id)
                .unwrap()
                .eliminated = true;
            self.assault.disengage(unit.id);
        }
        let mut text = format!("#{} lost {lost} TOE ({percent}%); {left} left. ", unit.id);
        if capture > 0 {
            text.push_str(&format!("{prisoners} captured ({capture}%). "));
        }
        if u32::from(lost) * 10 >= u32::from(unit.toe) * 3 && left > 0 {
            text.push_str("+3 DP. ");
        }
        text
    }

    pub(super) fn close_assault(
        &mut self,
        a: Infantry,
        d: Infantry,
        defense: Defense,
        shift: i8,
    ) -> Result<String, &'static str> {
        let from = self.own(a.id)?.hex;
        let target = self
            .pieces
            .iter()
            .find(|p| p.id == d.id && p.side != self.active && !p.eliminated)
            .ok_or("Choose a surviving enemy defender.")?;
        let to = target.hex;
        if !adjacent(from, to) {
            return Err("Assault an adjacent hex in this section.");
        }
        if self
            .pieces
            .iter()
            .any(|p| !p.eliminated && p.hex == to && p.id != d.id)
        {
            return Err("Use Combat result for a stacked defense.");
        }
        if self.barrage.pinned(a.id)
            || self.armor_targets.values().any(|&id| id == a.id)
            || self.armor_targets.contains_key(&to)
        {
            return Err(
                "Pinned attackers and units already committed to anti-armor fire cannot assault.",
            );
        }
        for unit in [a, d] {
            if unit.toe == 0
                || unit.rating == 0
                || self
                    .barrage
                    .remaining(unit.id)
                    .is_some_and(|n| n != unit.toe)
            {
                return Err("Use positive ratings and the current positive TOE for both counters.");
            }
        }
        if self.assault.attacks.contains_key(&to)
            || self.assault.attacks.values().any(|&id| id == a.id)
        {
            return Err("That hex or attacking unit has already resolved an assault this segment.");
        }
        self.assault.attacks.insert(to, a.id);
        self.in_combat = true;
        let mut report = format!("§15 #{} → #{} at {to}. ", a.id, d.id);
        if defense == Defense::Surrender {
            report.push_str("Surrender. ");
            report.push_str(&self.infantry_losses(d, 100, true, 100));
            return Ok(report);
        }
        let mut pending = Pending {
            attacker: a.id,
            defender: d,
            origin: to,
            required: 3,
            percent: 0,
            overrun: false,
            capture: 0,
            uncommitted: defense == Defense::Uncommitted,
        };
        if pending.uncommitted {
            report.push_str("No defense committed. +3 DP. ");
        } else {
            let ar = self.combat_roll()?;
            let dr = self.combat_roll()?;
            let raw = if self.barrage.pinned(d.id) {
                0
            } else {
                d.raw()
            };
            let result = chart::resolve(a.raw(), raw, shift, ar, dr)?;
            let capture = self.capture_percent(result.attacker_capture)?;
            pending.capture = self.capture_percent(result.defender_capture)?;
            pending.percent = result.defender_pct;
            pending.overrun = result.overrun;
            pending.required = result.retreat;
            report.push_str(&format!(
                "Differential {:+}, column {}, rolls {ar}/{dr}. ",
                result.differential,
                result.column + 1
            ));
            if result.overrun {
                report.push_str("Overrun. ");
            }
            report.push_str(&self.infantry_losses(a, result.attacker_pct, true, capture));
            if result.retreat == 0
                || chart::losses(d.toe, d.rating, result.defender_pct, result.overrun) == d.toe
            {
                report.push_str(&self.infantry_losses(
                    d,
                    result.defender_pct,
                    result.overrun,
                    pending.capture,
                ));
                if self.barrage.remaining(d.id) == Some(0) {
                    report.push_str("Attacker +3 RP.");
                } else if self.barrage.remaining(a.id) != Some(0) {
                    if result.engaged {
                        self.assault.engagements.insert((a.id, d.id));
                        report.push_str("Engaged.");
                    } else {
                        report.push_str("In contact.");
                    }
                }
                return Ok(report);
            }
        }
        report.push_str(&format!(
            "Defender: retreat {} or stand. Base losses {}%.",
            pending.required, pending.percent
        ));
        self.assault.pending = Some(pending);
        Ok(report)
    }

    pub fn retreat_choices(&self, path: &[HexId]) -> Vec<HexId> {
        let Some(pending) = &self.assault.pending else {
            return vec![];
        };
        if path.len() >= usize::from(pending.required) {
            return vec![];
        }
        let at = path.last().copied().unwrap_or(pending.origin);
        let enemy = self
            .pieces
            .iter()
            .find(|p| p.id == pending.attacker)
            .unwrap()
            .hex;
        Direction::ALL
            .iter()
            .filter_map(|&dir| at.neighbor(dir))
            .filter(|&next| {
                next.section() == at.section()
                    && geometry::contains_hex(next)
                    && distance(next, enemy) > distance(at, enemy)
                    && !(self.active == Side::Axis
                        && next.section() == MapSection::A
                        && next.row() < 9)
                    && !self
                        .pieces
                        .iter()
                        .any(|p| !p.eliminated && p.side == self.active && p.hex == next)
            })
            .collect()
    }

    pub(super) fn retreat(
        &mut self,
        path: &[HexId],
        surface: Surface,
        major_city: bool,
    ) -> Result<String, &'static str> {
        let p = self
            .assault
            .pending
            .clone()
            .ok_or("No retreat is pending.")?;
        for (i, next) in path.iter().enumerate() {
            if !self.retreat_choices(&path[..i]).contains(next) {
                return Err("Each retreat step must move away into an available neighboring hex.");
            }
        }
        let id = p.defender.id;
        let mut report = format!("§15.82 #{id}: ");
        if let Some(&end) = path.last() {
            // Only foot infantry are eligible. Their terrain costs use the
            // non-motorized band, regardless of the remaining allowance.
            let (halves, _) = self.march_halves(&Route {
                id,
                path: path.to_vec(),
                surface,
                cpa: 10,
                cohesion: 0,
                fuel: None,
            })?;
            *self.assault.retreat_halves.entry(id).or_default() += halves;
            let piece = self.pieces.iter_mut().find(|piece| piece.id == id).unwrap();
            piece.hex = end;
            piece.dug_in = false;
            self.assault.disengage(id);
            report.push_str(&format!(
                "{} → {end}, {} CP. Attacker +3 RP. ",
                p.origin,
                super::quantity(super::march::points(halves))
            ));
        } else {
            report.push_str("Stood. ");
        }
        let missed = p.required - path.len() as u8;
        let penalty = if major_city {
            report.push_str("Major city. ");
            0
        } else {
            missed * 10
        };
        let losses = p.percent + penalty;
        if penalty > 0 {
            report.push_str(&format!("+{penalty}% for standing. "));
        }
        report.push_str(&self.infantry_losses(p.defender, losses, p.overrun, p.capture));
        self.assault.pending = None;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabletop::{Calendar, Order, Piece, Setup};

    fn battle(defense: Defense) -> Game {
        let counter = |id, side, hex: &str| Piece {
            id,
            side,
            hex: hex.parse().unwrap(),
            identity: format!("Infantry {id}"),
            supplies: None,
            dug_in: true,
            eliminated: false,
        };
        let mut g = Game::new(Setup {
            name: "Assault".into(),
            calendar: Calendar::new(1, 1).unwrap(),
            mode: None,
            scenario: None,
            first: Side::Axis,
            seed: 2026,
            pieces: vec![
                counter(1, Side::Axis, "D1026"),
                counter(2, Side::Commonwealth, "D1027"),
                counter(3, Side::Axis, "D1029"),
            ],
        })
        .unwrap();
        let unit = |id| Infantry {
            id,
            toe: 10,
            rating: 4,
        };
        g.apply(Order::Assault {
            attacker: unit(1),
            defender: unit(2),
            defense,
            shift: 3,
        })
        .unwrap();
        g
    }

    fn retreat(path: &[&str], major_city: bool) -> Order {
        Order::Retreat {
            path: path.iter().map(|s| s.parse().unwrap()).collect(),
            surface: Surface::Map,
            major_city,
        }
    }

    #[test]
    fn replay_locks_pending_roll_and_rejects_illegal_steps_atomically() {
        let mut g = battle(Defense::Fight);
        assert!(g.log.last().unwrap().contains("rolls 23/13"));
        let save = g.save();
        g = Game::load(&save).unwrap();
        for order in [
            Order::EndCombat {},
            Order::Roll {},
            Order::EndTurn {
                note: "Done".into(),
            },
            retreat(&["D1026"], false),
            retreat(&["D1028", "D1029"], false),
        ] {
            assert!(g.apply(order).is_err());
            assert_eq!(g.save(), save);
        }
        let mut stand = g.clone();
        stand.apply(retreat(&[], false)).unwrap();
        assert_eq!(stand.barrage.remaining(2), Some(7));
        assert!(stand.pieces[1].dug_in);
        g.apply(retreat(&["D1028"], false)).unwrap();
        assert_eq!(g.barrage.remaining(2), Some(8));
        assert!(!g.pieces[1].dug_in);
        assert_eq!(g.assault, Game::load(&g.save()).unwrap().assault);
        g.apply(Order::EndCombat {}).unwrap();
    }

    #[test]
    fn uncommitted_defense_cannot_enter_enemy_hex_and_city_waives_only_skipped_steps() {
        let mut g = battle(Defense::Uncommitted);
        assert!(g.apply(retreat(&["D1028", "D1029"], false)).is_err());
        let mut city = g.clone();
        city.apply(retreat(&["D1028"], true)).unwrap();
        assert_eq!(city.barrage.remaining(2), Some(10));
        g.apply(retreat(&["D1028"], false)).unwrap();
        assert_eq!(g.barrage.remaining(2), Some(8));
        assert_eq!(g.assault.retreat_cp(2), city.assault.retreat_cp(2));
    }

    #[test]
    fn surrender_captures_the_whole_counter_without_retreat() {
        let g = battle(Defense::Surrender);
        assert!(g.pieces[1].eliminated && g.assault.pending.is_none());
        assert!(g.log.last().unwrap().contains("10 captured"));
    }
}
