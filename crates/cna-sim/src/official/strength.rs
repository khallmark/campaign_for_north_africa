//! Land §§11.33–38. One allocation covers a single target, across all firing hexes.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fire {
    Barrage,
    AntiArmor,
    CloseAssault,
    Probe,
    Flak,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allocation {
    pub fire: Fire,
    /// (combat rating, committed TOE) pairs from the participating formations.
    pub attack: Vec<(u16, u16)>,
    pub defense: Vec<(u16, u16)>,
}

fn raw(terms: &[(u16, u16)]) -> Result<u64, &'static str> {
    if terms.is_empty() || terms.iter().any(|&(_, toe)| toe == 0) {
        return Err("Enter a rating and positive TOE for each participant.");
    }
    Ok(terms
        .iter()
        .map(|&(r, t)| u64::from(r) * u64::from(t))
        .sum())
}

pub(crate) fn actual(n: u64) -> u64 {
    (n + 5) / 10
}

impl Allocation {
    pub(crate) fn barrage_points(&self) -> Result<(u64, u64), &'static str> {
        if self.fire != Fire::Barrage || !self.defense.is_empty() {
            return Err("Use a barrage allocation with no defense terms.");
        }
        let total = raw(&self.attack)?;
        Ok((total, actual(total)))
    }

    pub fn summary(&self) -> Result<String, &'static str> {
        let a = raw(&self.attack)?;
        let label = match self.fire {
            Fire::Barrage => "Barrage",
            Fire::AntiArmor => "Anti-armor",
            Fire::CloseAssault => "Close assault",
            Fire::Probe => "Probe",
            Fire::Flak => "AA/Flak",
        };
        if matches!(self.fire, Fire::CloseAssault | Fire::Probe) {
            let d = raw(&self.defense)?;
            let (x, y) = if a < 10 && d < 10 {
                (a, d)
            } else {
                (actual(a), actual(d))
            };
            Ok(format!(
                "{label} · Attack {a} raw → {x} actual · Defense {d} raw → {y} actual"
            ))
        } else {
            if !self.defense.is_empty() {
                return Err("Only close assault and probe compare both forces.");
            }
            let x = if self.fire == Fire::Flak {
                a
            } else {
                actual(a)
            };
            Ok(format!("{label} · {a} raw → {x} actual"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_target_rounds_once() {
        let mut allocation = Allocation {
            fire: Fire::Barrage,
            attack: vec![(9, 3), (18, 3), (9, 3)],
            defense: vec![],
        };
        for (terms, expected) in [
            (allocation.attack.clone(), "108 raw → 11 actual"),
            (vec![(4, 1)], "4 raw → 0 actual"),
            (vec![(4, 1), (1, 1)], "5 raw → 1 actual"),
        ] {
            allocation.attack = terms;
            assert!(allocation.summary().unwrap().ends_with(expected));
        }
        allocation.fire = Fire::Flak;
        allocation.attack = vec![(4, 2)];
        assert!(allocation.summary().unwrap().ends_with("8 raw → 8 actual"));
        allocation.defense = vec![(1, 1)];
        assert!(allocation.summary().is_err());
    }

    #[test]
    fn small_force_exception_requires_both_sides() {
        for fire in [Fire::CloseAssault, Fire::Probe] {
            let mut allocation = Allocation {
                fire,
                attack: vec![(6, 7), (3, 3), (7, 2)],
                defense: vec![(3, 1)],
            };
            assert!(allocation
                .summary()
                .unwrap()
                .contains("65 raw → 7 actual · Defense 3 raw → 0 actual"));
            allocation.attack = vec![(9, 1)];
            assert!(allocation
                .summary()
                .unwrap()
                .contains("9 raw → 9 actual · Defense 3 raw → 3 actual"));
            allocation.defense = vec![(5, 2)];
            assert!(allocation
                .summary()
                .unwrap()
                .contains("9 raw → 1 actual · Defense 10 raw → 1 actual"));
            allocation.defense.clear();
            assert!(allocation.summary().is_err());
        }
    }
}
