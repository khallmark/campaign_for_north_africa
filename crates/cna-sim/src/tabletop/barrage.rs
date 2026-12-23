//! §12.6: one final land salvo. Players coordinate simultaneous fire, positions,
//! ammunition and the assignment of truck losses outside this resolver.
use super::{Allocation, Game};
use cna_map::hex::{Direction, HexId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Infantry,
    Armor,
    Gun,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Salvo {
    pub attacker: usize,
    pub defender: usize,
    pub allocation: Allocation,
    pub target: Target,
    pub toe: u16,
    /// Best single defensive shift, not a sum (§12.34).
    pub shift: u8,
    pub trucks: u16,
    pub mounted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    fired: BTreeSet<(HexId, usize)>,
    pins: BTreeSet<usize>,
    pub(super) toe: BTreeMap<usize, u16>,
}

impl State {
    pub fn pinned(&self, id: usize) -> bool {
        self.pins.contains(&id)
    }

    pub fn remaining(&self, id: usize) -> Option<u16> {
        self.toe.get(&id).copied()
    }

    pub(super) fn end_segment(&mut self) {
        self.fired.clear();
        self.pins.clear();
    }
}

// §12.6 columns 1–2, 3–4, …, 17+. Each row gives the first sequential
// dice result producing the indicated effect. 67 means never.
fn land(target: Target, column: usize, roll: u8) -> (u16, bool) {
    let (pin, one, two) = match target {
        Target::Infantry => (
            [54, 45, 42, 35, 25, 21, 11, 11, 11],
            [67, 67, 66, 65, 62, 45, 36, 33, 32],
            [67, 67, 67, 67, 67, 67, 65, 61, 56],
        ),
        Target::Armor => (
            [63, 55, 46, 41, 32, 23, 15, 11, 11],
            [67, 67, 67, 67, 67, 67, 64, 63, 55],
            [67; 9],
        ),
        Target::Gun => (
            [67; 9],
            [62, 55, 51, 41, 31, 23, 13, 11, 11],
            [67, 67, 67, 67, 67, 65, 61, 55, 41],
        ),
    };
    let losses = u16::from(roll >= one[column]) + u16::from(roll >= two[column]);
    (losses, roll >= pin[column])
}

fn truck_losses(column: usize, roll: u8) -> u16 {
    let one = [67, 65, 63, 61, 56, 54, 51, 43, 33];
    let two = [67, 67, 67, 67, 64, 64, 62, 62, 62];
    u16::from(roll >= one[column]) + u16::from(roll >= two[column])
}

impl Game {
    // §12.42: target die first, not sorted and not added.
    pub(super) fn combat_roll(&mut self) -> Result<u8, &'static str> {
        Ok(10 * self.die()? + self.die()?)
    }

    pub(super) fn resolve_barrage(&mut self, salvo: &Salvo) -> Result<String, &'static str> {
        let id = salvo.defender;
        let from = self.own(salvo.attacker)?.hex;
        let index = self
            .pieces
            .iter()
            .position(|p| p.id == id && p.side != self.active && !p.eliminated)
            .ok_or("Choose a surviving enemy counter.")?;
        let to = self.pieces[index].hex;
        if from.section() != to.section()
            || !Direction::ALL.iter().any(|&d| from.neighbor(d) == Some(to))
        {
            return Err("Barrage requires an adjacent target in the same map section.");
        }
        if self.barrage.fired.contains(&(from, id)) {
            return Err("This hex already barraged that target this Combat Segment (§12.32).");
        }
        if salvo.toe == 0 || self.barrage.remaining(id).is_some_and(|n| n != salvo.toe) {
            return Err("Enter the target’s current positive TOE strength.");
        }
        if salvo.mounted && (salvo.target != Target::Infantry || salvo.trucks == 0) {
            return Err("Mounted infantry requires eligible trucks.");
        }
        let (raw, points) = salvo.allocation.barrage_points()?;
        if points == 0 {
            return Err("Barrage requires at least one actual point.");
        }
        let column = ((points - 1) / 2).min(8) as usize;
        let mut report = format!(
            "§12.6 Barrage {} ({from}) → {:?} {id} ({to}): {raw} raw → {points} actual, left {}. ",
            salvo.attacker, salvo.target, salvo.shift
        );
        let (loss, pin) = match column.checked_sub(usize::from(salvo.shift)) {
            Some(c) => {
                let roll = self.combat_roll()?;
                report.push_str(&format!("Roll {roll}. "));
                land(salvo.target, c, roll)
            }
            None => {
                report.push_str("Below first column. ");
                (0, false)
            }
        };
        let lost = loss.min(salvo.toe);
        let remaining = salvo.toe - lost;
        report.push_str(&format!("Lost {lost} TOE; {remaining} remaining. "));
        if remaining == 0 {
            report.push_str("Eliminated. ");
        } else if pin {
            report.push_str("Pinned. ");
        } else if lost == 0 {
            report.push_str("No effect. ");
        }
        // §12.46: even when terrain negates the land attack, trucks get no shift.
        if salvo.trucks > 0 {
            let roll = self.combat_roll()?;
            let direct = truck_losses(column, roll);
            let mounted = if salvo.mounted { lost } else { 0 };
            let total = (direct + mounted).min(salvo.trucks);
            report.push_str(&format!("Truck roll {roll} unshifted: {direct} + {mounted} mounted; {total} of {} trucks lost (assign manually).", salvo.trucks));
        }
        self.barrage.fired.insert((from, id));
        self.barrage.toe.insert(id, remaining);
        if remaining == 0 {
            self.pieces[index].eliminated = true;
            self.assault.disengage(id);
            self.barrage.pins.remove(&id);
        } else if pin {
            self.barrage.pins.insert(id);
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::official::{
        state::{Calendar, Side},
        strength::Fire,
    };
    use crate::tabletop::{Order, Piece, Setup};

    #[test]
    fn sequential_thresholds_and_numeric_pins() {
        use Target::*;
        assert_eq!(land(Infantry, 0, 53), (0, false));
        assert_eq!(land(Infantry, 0, 54), (0, true));
        assert_eq!(land(Infantry, 2, 65), (0, true));
        assert_eq!(land(Infantry, 2, 66), (1, true));
        assert_eq!(land(Infantry, 8, 55), (1, true));
        assert_eq!(land(Infantry, 8, 56), (2, true));
        assert_eq!(land(Armor, 6, 63), (0, true));
        assert_eq!(land(Armor, 6, 64), (1, true));
        assert_eq!(land(Gun, 5, 64), (1, false));
        assert_eq!(land(Gun, 5, 65), (2, false));
        assert_eq!(truck_losses(4, 55), 0);
        assert_eq!(truck_losses(4, 56), 1);
        assert_eq!(truck_losses(4, 63), 1);
        assert_eq!(truck_losses(4, 64), 2);
    }

    #[test]
    fn replay_preserves_dice_and_toe_but_segment_resets_pins_and_firing_hexes() {
        let piece = |id, side, hex: &str| Piece {
            id,
            side,
            identity: format!("Unit {id}"),
            hex: hex.parse().unwrap(),
            eliminated: false,
            dug_in: false,
            supplies: None,
        };
        let mut game = Game::new(Setup {
            name: "Barrage".into(),
            mode: None,
            scenario: None,
            seed: 23,
            calendar: Calendar::new(1, 1).unwrap(),
            first: Side::Axis,
            pieces: vec![
                piece(7, Side::Axis, "A1010"),
                piece(8, Side::Axis, "A1010"),
                piece(9, Side::Commonwealth, "A1011"),
                piece(10, Side::Commonwealth, "A1011"),
                piece(11, Side::Commonwealth, "A1012"),
            ],
        })
        .unwrap();
        let mut salvo = Salvo {
            attacker: 7,
            defender: 9,
            target: Target::Infantry,
            toe: 3,
            shift: 0,
            trucks: 3,
            mounted: true,
            allocation: Allocation {
                fire: Fire::Barrage,
                attack: vec![(10, 17)],
                defense: vec![],
            },
        };
        let order = |s: &Salvo| Order::Barrage {
            salvo: s.clone(),
            note: "Final salvo".into(),
        };
        let mut dice = game.clone();
        let roll = dice.die().unwrap() * 10 + dice.die().unwrap();
        let truck = dice.die().unwrap() * 10 + dice.die().unwrap();
        game.apply(order(&salvo)).unwrap();
        assert_eq!(game.rng, dice.rng);
        assert!(game
            .log
            .last()
            .unwrap()
            .contains(&format!("Truck roll {truck}")));
        assert!(game.barrage.pinned(9));
        salvo.toe -= land(Target::Infantry, 8, roll).0;
        assert_eq!(game.barrage.remaining(9), Some(salvo.toe));
        salvo.attacker = 8;
        assert!(game.apply(order(&salvo)).is_err());
        let mut gun = Salvo {
            defender: 11,
            target: Target::Gun,
            toe: 1,
            trucks: 0,
            mounted: false,
            ..salvo.clone()
        };
        assert!(game.apply(order(&gun)).is_err());
        gun.defender = 10;
        game.apply(order(&gun)).unwrap();
        assert!(game.pieces.iter().any(|p| p.id == 10 && p.eliminated));
        assert_eq!(game.barrage.remaining(10), Some(0));
        assert!(!game.barrage.pinned(10));
        assert_eq!(Game::load(&game.save()).unwrap(), game);
        game.apply(Order::EndCombat {}).unwrap();
        assert!(!game.barrage.pinned(9));
        assert_eq!(game.barrage.remaining(9), Some(salvo.toe));
        salvo.toe += 1;
        assert!(game.apply(order(&salvo)).is_err());
        salvo.toe -= 1;
        salvo.shift = 9;
        let mut dice = game.clone();
        let truck = dice.die().unwrap() * 10 + dice.die().unwrap();
        game.apply(order(&salvo)).unwrap();
        assert_eq!(game.rng, dice.rng);
        let direct = truck_losses(8, truck);
        assert!(game.log.last().unwrap().contains(&format!(
            "Truck roll {truck} unshifted: {direct} + 0 mounted"
        )));
        assert_eq!(game.barrage.remaining(9), Some(salvo.toe));
        assert_eq!(Game::load(&game.save()).unwrap(), game);
    }
}
