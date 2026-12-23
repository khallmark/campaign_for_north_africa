//! §14. One fully committed, uniform armor counter per side, with no withheld
//! strength, halftracks or additional participants. Both fire before losses.
use super::{Game, Side};
use crate::official::strength::actual;
use cna_map::hex::Direction;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Force {
    pub id: usize,
    pub toe: u16,
    pub protection: u16,
    pub rating: u16,
}

// §14.6: each pair of consecutive rolls shares a row; columns 0 through 16+.
#[rustfmt::skip]
const DAMAGE: [[u16; 17]; 18] = [
    [0,0,0,1,2,3,4,6,8,10,11,12,14,16,18,20,22],
    [0,0,0,1,3,4,5,6,8,10,11,13,15,17,19,20,22],
    [0,0,1,1,3,4,5,7,9,10,12,13,15,17,19,21,23],
    [0,0,1,2,4,5,6,8,9,11,12,14,16,18,20,21,23],
    [0,0,1,2,4,5,6,8,10,11,13,14,16,18,20,22,24],
    [0,0,2,3,4,6,7,9,10,12,13,15,17,19,20,22,24],
    [0,1,2,3,5,6,8,9,11,12,14,15,17,19,21,23,25],
    [0,1,2,3,5,7,8,10,11,13,14,16,18,20,21,23,25],
    [0,1,3,4,5,7,9,10,12,13,15,16,18,20,22,24,26],
    [0,2,3,4,6,7,9,11,12,14,15,17,19,21,22,24,26],
    [0,2,3,5,6,8,10,11,13,14,16,17,19,21,23,25,27],
    [0,2,4,5,7,8,10,12,13,15,16,18,20,22,23,25,27],
    [1,3,4,6,7,9,11,12,14,15,17,19,20,22,24,26,28],
    [1,3,4,6,8,9,11,13,14,16,17,20,21,23,25,27,29],
    [1,3,5,7,8,10,12,13,15,16,19,21,22,24,26,28,30],
    [1,4,5,7,8,10,12,14,15,17,19,22,23,25,27,29,31],
    [1,4,6,8,9,11,13,14,16,18,21,22,24,26,28,29,32],
    [2,4,6,8,9,11,13,15,17,19,21,23,24,26,28,30,32],
];

fn damage(roll: u8, strength: u64, shift: u8, phasing: bool) -> u16 {
    let row = (roll / 10 - 1) * 3 + (roll % 10 - 1) / 2;
    let column = (strength.min(16) as u8).saturating_sub(shift);
    DAMAGE[row.saturating_sub(u8::from(phasing)) as usize][column as usize]
}

impl Game {
    fn armor_index(&self, force: Force, side: Side) -> Result<usize, &'static str> {
        if force.protection == 0
            || force.toe == 0
            || self
                .barrage
                .remaining(force.id)
                .is_some_and(|n| n != force.toe)
        {
            return Err("Use current positive TOE and armor protection for both units.");
        }
        if self.barrage.pinned(force.id) && force.rating != 0 {
            return Err("A pinned unit cannot fire. Set its rating to zero.");
        }
        self.pieces
            .iter()
            .position(|p| p.id == force.id && p.side == side && !p.eliminated)
            .ok_or("Select surviving opponents.")
    }

    pub(super) fn anti_armor(
        &mut self,
        a: Force,
        d: Force,
        shift: u8,
    ) -> Result<String, &'static str> {
        let ai = self.armor_index(a, self.active)?;
        let di = self.armor_index(d, super::other(self.active))?;
        let from = self.pieces[ai].hex;
        let to = self.pieces[di].hex;
        if !Direction::ALL
            .iter()
            .any(|&dir| from.neighbor(dir) == Some(to))
        {
            return Err("Select an adjacent armor counter.");
        }
        if a.rating == 0 && d.rating == 0 {
            return Err("At least one side must fire.");
        }
        if self.armor_targets.contains_key(&to) {
            return Err("This hex already resolved anti-armor fire this segment.");
        }
        if self.armor_targets.values().any(|&id| id == a.id) {
            return Err("This attacker already committed all its TOE this segment.");
        }
        self.armor_targets.insert(to, a.id);
        let mut report = format!("§14.6 {from} ↔ {to}. ");
        let mut losses = [0; 2];
        for (i, (firing, target, terrain)) in [(a, d, shift), (d, a, 0)].into_iter().enumerate() {
            if firing.rating == 0 {
                continue;
            }
            let strength = actual(u64::from(firing.rating) * u64::from(firing.toe));
            let roll = self.combat_roll()?;
            let points = damage(roll, strength, terrain, i == 0);
            losses[i] = points.div_ceil(target.protection).min(target.toe);
            report.push_str(&format!("#{} roll {roll}: {points} damage. ", firing.id));
        }
        for (index, unit, loss) in [(di, d, losses[0]), (ai, a, losses[1])] {
            let left = unit.toe - loss;
            self.pieces[index].eliminated = left == 0;
            if left == 0 {
                self.assault.disengage(unit.id);
            }
            self.barrage.toe.insert(unit.id, left);
            report.push_str(&format!("#{} lost {loss} TOE; {left} left. ", unit.id));
        }
        self.in_combat = true;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabletop::{Calendar, Order, Piece, Setup};

    #[test]
    fn fire_is_simultaneous_and_limited_to_one_exchange_per_hex() {
        let piece = |id, side, hex: &str| Piece {
            id,
            side,
            hex: hex.parse().unwrap(),
            identity: format!("Tank {id}"),
            supplies: None,
            eliminated: false,
            dug_in: false,
        };
        let mut game = Game::new(Setup {
            name: "Armor".into(),
            mode: None,
            scenario: None,
            first: Side::Axis,
            seed: 23,
            calendar: Calendar::new(1, 1).unwrap(),
            pieces: vec![
                piece(1, Side::Axis, "A1010"),
                piece(2, Side::Commonwealth, "A1011"),
                piece(3, Side::Commonwealth, "A1011"),
            ],
        })
        .unwrap();
        let force = |id| Force {
            id,
            toe: 10,
            rating: 16,
            protection: 1,
        };
        let mut exchange = Order::AntiArmor {
            attacker: force(1),
            defender: force(2),
            shift: 0,
        };
        let mut surviving = game.clone();
        game.apply(exchange.clone()).unwrap();
        assert!(game.pieces[0].eliminated && game.pieces[1].eliminated);
        assert!(!game.pieces[2].eliminated);
        assert_eq!(Game::load(&game.save()).unwrap(), game);
        if let Order::AntiArmor {
            attacker, defender, ..
        } = &mut exchange
        {
            attacker.protection = 5;
            defender.protection = 5;
        }
        surviving.apply(exchange).unwrap();
        let mut replay = Game::load(&surviving.save()).unwrap();
        let mut attacker = force(1);
        attacker.toe = replay.barrage.remaining(1).unwrap();
        let repeat = Order::AntiArmor {
            attacker,
            defender: force(3),
            shift: 0,
        };
        assert!(replay
            .apply(repeat.clone())
            .unwrap_err()
            .contains("already resolved"));
        assert_eq!(replay, surviving);
        replay.apply(Order::EndCombat {}).unwrap();
        replay.apply(repeat).unwrap();
    }

    #[test]
    fn armor_chart_applies_row_and_column_shifts_independently() {
        assert_eq!(damage(35, 5, 0, false), 7);
        assert_eq!(damage(13, 5, 0, true), 3);
        assert_eq!(damage(11, 5, 0, true), 3);
        assert_eq!(damage(66, 9, 1, false), 17);
        assert_eq!(damage(66, 1, 2, false), 2);
        assert_eq!(damage(65, 20, 0, false), 32);
    }
}
