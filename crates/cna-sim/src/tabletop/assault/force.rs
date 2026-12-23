use super::{adjacent, chart, BTreeSet, Game, HexId};
use crate::official::strength::actual;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    Infantry,
    Tank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: usize,
    pub toe: u16,
    pub rating: u16,
    pub arm: Arm,
}

impl Unit {
    fn raw(self) -> u64 {
        u64::from(self.toe) * u64::from(self.rating)
    }
}

#[derive(Default)]
pub(super) struct Strength {
    pub(super) raw: u64,
    pub(super) tank_raw: u64,
    pub(super) tanks: u64,
    pub(super) support: u64,
}

impl Strength {
    fn unsupported(&self) -> u64 {
        self.tanks.saturating_sub(self.support)
    }

    pub(super) fn effective(&self, enemy: u64) -> u64 {
        let points = |n| {
            if self.raw < 10 && enemy < 10 {
                n
            } else {
                actual(n)
            }
        };
        // §15.4 reduces only the tank contribution, never supporting infantry.
        let penalty = self
            .unsupported()
            .div_ceil(3)
            .min(4)
            .min(points(self.tank_raw));
        points(self.raw) - penalty
    }

    fn summary(&self, enemy: u64) -> String {
        let mut label = format!("{} raw → {} actual", self.raw, self.effective(enemy));
        if self.tanks > 0 {
            label.push_str(&format!(" ({} unsupported tank TOE)", self.unsupported()));
        }
        label
    }
}

pub(super) struct Matchup {
    pub origin: HexId,
    pub target: HexId,
    pub differential: i64,
    pub column: usize,
    pub summary: String,
}

impl Game {
    fn force(&self, units: &[Unit], attacking: bool) -> Result<(HexId, Strength), &'static str> {
        let mut ids = BTreeSet::new();
        let mut hex = None;
        let mut strength = Strength::default();
        for &u in units {
            if !ids.insert(u.id) {
                return Err("Commit each counter only once.");
            }
            let p = self
                .pieces
                .iter()
                .find(|p| p.id == u.id && !p.eliminated && (p.side == self.active) == attacking)
                .ok_or("Choose surviving counters on the correct side.")?;
            if *hex.get_or_insert(p.hex) != p.hex {
                return Err("Commit a single hex per side.");
            }
            if u.toe == 0
                || u.rating == 0
                || self.barrage.remaining(u.id).is_some_and(|n| n != u.toe)
            {
                return Err("Use positive ratings and the current positive TOE for all counters.");
            }
            if attacking
                && (self.assault.committed.contains(&u.id)
                    || self.armor_targets.values().any(|&id| id == u.id))
            {
                return Err("An attacker has already fought this segment.");
            }
            if self.barrage.pinned(u.id) {
                if attacking {
                    return Err("Pinned attackers cannot assault.");
                }
                continue;
            }
            strength.raw += u.raw();
            match u.arm {
                Arm::Infantry => strength.support += u64::from(u.toe),
                Arm::Tank => {
                    strength.tanks += u64::from(u.toe);
                    strength.tank_raw += u.raw();
                }
            }
        }
        let hex = hex.ok_or("Choose at least one counter per side.")?;
        if !attacking
            && self
                .pieces
                .iter()
                .any(|p| !p.eliminated && p.hex == hex && !ids.contains(&p.id))
        {
            return Err("Include every surviving counter in the defending hex.");
        }
        Ok((hex, strength))
    }

    pub(super) fn matchup(
        &self,
        attackers: &[Unit],
        defenders: &[Unit],
        shift: i8,
    ) -> Result<Matchup, &'static str> {
        let (origin, a) = self.force(attackers, true)?;
        let (target, d) = self.force(defenders, false)?;
        if !adjacent(origin, target) {
            return Err("Assault an adjacent hex in this section.");
        }
        if self.assault.attacks.contains(&target) || self.armor_targets.contains_key(&target) {
            return Err("That hex has already fought this segment.");
        }
        let differential = a.effective(d.raw) as i64 - d.effective(a.raw) as i64;
        let column = chart::column(a.raw, d.raw, differential, shift);
        let summary = format!("Attack {} · Defense {}", a.summary(d.raw), d.summary(a.raw));
        Ok(Matchup {
            origin,
            target,
            differential,
            column,
            summary,
        })
    }

    pub fn assault_preview(
        &self,
        attackers: &[Unit],
        defenders: &[Unit],
        shift: i8,
    ) -> Result<String, &'static str> {
        let m = self.matchup(attackers, defenders, shift)?;
        Ok(format!(
            "{} · Differential {:+}, column {}",
            m.summary,
            m.differential,
            m.column + 1
        ))
    }
}

// §15.83: round once for the hex, then remove whole TOE in the order chosen.
pub(super) fn allocate(units: &[Unit], pct: u8, round_up: bool) -> Vec<u16> {
    let scaled = units.iter().map(|u| u.raw()).sum::<u64>() * u64::from(pct);
    let mut due = if round_up {
        scaled.div_ceil(100)
    } else {
        scaled / 100
    };
    units
        .iter()
        .map(|u| {
            let rate = u64::from(u.rating);
            let count = due.div_ceil(rate).min(u64::from(u.toe));
            due = due.saturating_sub(count * rate);
            count as u16
        })
        .collect()
}
