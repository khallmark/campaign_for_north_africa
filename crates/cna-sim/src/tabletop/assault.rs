//! §15: one attacking hex against one defending hex, in agreed casualty order.
mod chart;
mod force;
use force::allocate;
pub use force::{Arm, Unit};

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

impl From<Infantry> for Unit {
    fn from(value: Infantry) -> Self {
        Self {
            id: value.id,
            toe: value.toe,
            rating: value.rating,
            arm: Arm::Infantry,
        }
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
    pub defenders: Vec<Unit>,
    pub origin: HexId,
    pub required: u8,
    pub percent: u8,
    pub overrun: bool,
    capture: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub pending: Option<Pending>,
    attacks: BTreeSet<HexId>,
    committed: BTreeSet<usize>,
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
        self.committed.clear();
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

    fn force_losses(&mut self, units: &[Unit], percent: u8, round_up: bool, capture: u8) -> String {
        let losses = allocate(units, percent, round_up);
        let committed = units.iter().map(|u| u64::from(u.toe)).sum::<u64>();
        let total = losses.iter().map(|&n| u64::from(n)).sum::<u64>();
        let mut text = String::new();
        if units.len() > 1 {
            text.push_str(&format!("Force losses {percent}%. "));
        }
        // §15.86: captures are a share of raw points actually removed.
        let removed = units
            .iter()
            .zip(&losses)
            .map(|(u, &n)| u64::from(u.rating) * u64::from(n))
            .sum::<u64>();
        let mut due = (removed * u64::from(capture)).div_ceil(100);
        for (unit, lost) in units.iter().zip(losses) {
            let left = unit.toe - lost;
            self.barrage.toe.insert(unit.id, left);
            if left == 0 {
                self.pieces
                    .iter_mut()
                    .find(|p| p.id == unit.id)
                    .unwrap()
                    .eliminated = true;
                self.assault.disengage(unit.id);
            }
            text.push_str(&format!("#{} lost {lost} TOE", unit.id));
            if units.len() == 1 {
                text.push_str(&format!(" ({percent}%)"));
            }
            text.push_str(&format!("; {left} left. "));
            if due > 0 && lost > 0 {
                let rate = u64::from(unit.rating);
                let captured = due.div_ceil(rate).min(u64::from(lost));
                due = due.saturating_sub(captured * rate);
                text.push_str(&format!(
                    "{captured} captured ({capture}%, {:?}). ",
                    unit.arm
                ));
            }
        }
        if total * 10 >= committed * 3 && total < committed {
            text.push_str("+3 DP. ");
        }
        text
    }

    pub(super) fn close_assault(
        &mut self,
        attackers: &[Unit],
        defenders: &[Unit],
        defense: Defense,
        shift: i8,
    ) -> Result<String, &'static str> {
        let m = self.matchup(attackers, defenders, shift)?;
        self.assault.attacks.insert(m.target);
        self.assault
            .committed
            .extend(attackers.iter().map(|u| u.id));
        self.in_combat = true;
        let mut report = format!("§15 {} → {}. ", m.origin, m.target);
        if defense == Defense::Surrender {
            report.push_str("Surrender. ");
            report.push_str(&self.force_losses(defenders, 100, true, 100));
            return Ok(report);
        }
        let mut pending = Pending {
            attacker: attackers[0].id,
            defenders: defenders.to_vec(),
            origin: m.target,
            required: 3,
            percent: 0,
            overrun: false,
            capture: 0,
        };
        if defense == Defense::Uncommitted {
            report.push_str("No defense committed. +3 DP. ");
        } else {
            let ar = self.combat_roll()?;
            let dr = self.combat_roll()?;
            let result = chart::roll(m.differential, m.column, ar, dr)?;
            let capture = self.capture_percent(result.attacker_capture)?;
            pending.capture = self.capture_percent(result.defender_capture)?;
            pending.percent = result.defender_pct;
            pending.overrun = result.overrun;
            pending.required = result.retreat;
            report.push_str(&format!(
                "{}. Differential {:+}, column {}, rolls {ar}/{dr}. ",
                m.summary,
                result.differential,
                result.column + 1
            ));
            if result.overrun {
                report.push_str("Overrun. ");
            }
            report.push_str(&self.force_losses(attackers, result.attacker_pct, true, capture));
            if result.retreat == 0
                || defenders
                    .iter()
                    .zip(allocate(defenders, result.defender_pct, result.overrun))
                    .all(|(u, n)| u.toe == n)
            {
                report.push_str(&self.force_losses(
                    defenders,
                    result.defender_pct,
                    result.overrun,
                    pending.capture,
                ));
                let alive = |u: &Unit| self.barrage.remaining(u.id) != Some(0);
                if !defenders.iter().any(alive) {
                    report.push_str("Attacker +3 RP.");
                } else if attackers.iter().any(alive) {
                    if result.engaged {
                        for a in attackers.iter().copied().filter(alive) {
                            for d in defenders.iter().copied().filter(alive) {
                                self.assault.engagements.insert((a.id, d.id));
                            }
                        }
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
        let mut report = String::from("§15.82 ");
        let missed = p.required - path.len() as u8;
        let penalty = if major_city {
            report.push_str("Major city. ");
            0
        } else {
            missed * 10
        };
        if penalty > 0 {
            report.push_str(&format!("+{penalty}% for standing. "));
        }
        let casualties = self.force_losses(&p.defenders, p.percent + penalty, p.overrun, p.capture);
        if let Some(&end) = path.last() {
            for unit in &p.defenders {
                let id = unit.id;
                if self.barrage.remaining(id) == Some(0) {
                    continue;
                }
                let (halves, _) = self.march_halves(&Route {
                    id,
                    path: path.to_vec(),
                    surface,
                    cpa: if unit.arm == Arm::Tank { 11 } else { 10 },
                    cohesion: 0,
                    fuel: None,
                })?;
                *self.assault.retreat_halves.entry(id).or_default() += halves;
                let piece = self.pieces.iter_mut().find(|piece| piece.id == id).unwrap();
                piece.hex = end;
                piece.dug_in = false;
                self.assault.disengage(id);
                report.push_str(&format!(
                    "#{id}: {} → {end}, {} CP. ",
                    p.origin,
                    super::quantity(super::march::points(halves))
                ));
            }
            report.push_str("Attacker +3 RP. ");
        } else {
            report.push_str("Stood. ");
        }
        report.push_str(&casualties);
        self.assault.pending = None;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabletop::{Calendar, Order, Piece, Setup};

    fn setup() -> Setup {
        let counter = |id, side, hex: &str| Piece {
            id,
            side,
            hex: hex.parse().unwrap(),
            identity: format!("Infantry {id}"),
            supplies: None,
            dug_in: true,
            eliminated: false,
        };
        Setup {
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
        }
    }

    fn battle(defense: Defense) -> Game {
        let mut g = Game::new(setup()).unwrap();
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

    fn mixed() -> (Game, Vec<Unit>, Vec<Unit>) {
        let mut s = setup();
        for i in 0..2 {
            let mut tank = s.pieces[i].clone();
            tank.id = i + 4;
            tank.identity = format!("Tank {i}");
            s.pieces.push(tank);
        }
        let stack = |id| {
            vec![
                Unit {
                    id,
                    arm: Arm::Infantry,
                    toe: 4,
                    rating: 4,
                },
                Unit {
                    id: id + 3,
                    arm: Arm::Tank,
                    toe: 6,
                    rating: 7,
                },
            ]
        };
        (Game::new(s).unwrap(), stack(1), stack(2))
    }

    #[test]
    fn support_penalties_apply_to_each_force_before_comparing_strengths() {
        let (g, mut a, d) = mixed();
        for (tanks, expected) in [(2, 0), (4, 1), (15, 7)] {
            a[1].toe = tanks;
            let m = g.matchup(&a[1..], &d, 0).unwrap();
            assert_eq!(m.differential, expected - 5);
        }
        a[1].toe = 4;
        // 44 raw rounds to 4, with all four tanks supported. The defender
        // has 58 raw but must subtract one for two unsupported tanks.
        assert_eq!(g.matchup(&a, &d, 0).unwrap().differential, -1);
        assert_eq!(g.matchup(&a, &d, 0).unwrap().column, 6);
    }

    #[test]
    fn invalid_stacks_never_roll_or_commit_and_surrender_locks_every_attacker() {
        let (mut g, a, d) = mixed();
        let submit = |attackers, defenders| Order::CombinedAssault {
            attackers,
            defenders,
            defense: Defense::Surrender,
            shift: 0,
        };
        let before = g.save();
        for order in [
            submit(vec![], d.clone()),
            submit(a.clone(), vec![d[0]]),
            submit(vec![a[0], a[0]], d.clone()),
            submit(vec![a[0], Unit { id: 3, ..a[1] }], d.clone()),
            submit(a.clone(), vec![d[0], a[1]]),
        ] {
            assert!(g.apply(order).is_err());
            assert_eq!(g.save(), before);
        }
        g.apply(submit(a, d)).unwrap();
        assert_eq!(g.assault.committed, BTreeSet::from([1, 4]));
        assert!(g.pieces[1].eliminated && g.pieces[4].eliminated);
        assert_eq!(g.pieces, Game::load(&g.save()).unwrap().pieces);
    }

    #[test]
    fn retreat_moves_and_prices_only_survivors_after_losses_spill_over() {
        let (mut g, attackers, mut defenders) = mixed();
        defenders[0].toe = 1;
        g.apply(Order::CombinedAssault {
            attackers,
            defenders,
            defense: Defense::Uncommitted,
            shift: 0,
        })
        .unwrap();
        // Skipping two steps costs 20% of 46 raw, taking one TOE of each arm.
        g.apply(retreat(&["D1028"], false)).unwrap();
        assert!(g.pieces[1].eliminated);
        assert_eq!(g.pieces[1].hex.to_string(), "D1027");
        assert_eq!(g.assault.retreat_cp(2), None);
        assert_eq!(g.barrage.remaining(5), Some(5));
        assert_eq!(g.pieces[4].hex.to_string(), "D1028");
        assert!(g.assault.retreat_cp(5).is_some());
        assert_eq!(g.pieces, Game::load(&g.save()).unwrap().pieces);
    }

    #[test]
    fn pooled_losses_spill_across_arms_and_capture_rounds_once() {
        let (mut g, _, mut d) = mixed();
        d[0].toe = 1;
        // 20% of 46 raw floors to 9. Four infantry points plus seven
        // tank points satisfy it. A tenth of the 11 removed needs one infantry.
        let log = g.force_losses(&d, 20, false, 10);
        assert_eq!(g.barrage.remaining(2), Some(0));
        assert_eq!(g.barrage.remaining(5), Some(5));
        assert_eq!(log.matches("captured").count(), 1);
        assert!(!log.contains("+3 DP"));
    }
}
