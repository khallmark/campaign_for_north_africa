//! L21 §§29.1, 29.61: roll independently each Operations Stage. Use the
//! original named seasons (R79 physical p101), not its reversed turn bands.
//! Weather.png relabels those rows instead, contradicting §29.1's summer 53
//! example. The location rolls agree in both sources (R79 physical p103).
use super::{rng::RecordedRng, state::Calendar};
use cna_map::hex::MapSection;
use std::num::NonZeroU32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Condition {
    Normal,
    Hot,
    Sandstorm,
    Rainstorm,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    roll: u32,
    condition: Condition,
    location: Option<u32>,
}

impl Weather {
    pub fn is_hot(&self) -> bool {
        self.condition == Condition::Hot
    }

    fn storm_sections(&self) -> &'static [MapSection] {
        use MapSection::{A, B, C, D, E};
        match self.location {
            None => &[],
            Some(1) => &[A, B],
            Some(2) => &[C, D],
            Some(3) => &[D, E],
            Some(4) => &[B, C],
            Some(5) => &[B, D],
            Some(6) => &[B, C, D],
            _ => unreachable!("location is a d6"),
        }
    }

    /// Regional gate for land sites (§§29.42, 29.54). For Nile Delta hexes
    /// the caller must exempt sandstorms (§29.41); section E alone can't
    /// distinguish them. Malta never appears in a storm region.
    pub fn construction_allowed(&self, section: MapSection) -> bool {
        !self.storm_sections().contains(&section)
    }

    /// §§29.44, 29.56: the only half-point step is a motorized road.
    pub(crate) fn march_halves(&self, section: MapSection, base: u32) -> Result<u32, &'static str> {
        if !self.storm_sections().contains(&section) {
            return Ok(base);
        }
        if section == MapSection::E {
            return Err("Use Move to adjudicate Nile Delta storm exceptions (§29.41, §29.58).");
        }
        Ok(match self.condition {
            Condition::Sandstorm => base * 2,
            Condition::Rainstorm => base.max(2),
            _ => unreachable!("only storms have a location"),
        })
    }

    pub fn delta_exception(&self, section: MapSection) -> bool {
        section == MapSection::E
            && self.condition == Condition::Sandstorm
            && !self.construction_allowed(section)
    }

    pub fn summary(&self) -> String {
        let mut result = format!("Weather {}: {:?}", self.roll, self.condition);
        if let Some(location) = self.location {
            let sections = self.storm_sections();
            let names = sections.iter().map(ToString::to_string).collect::<Vec<_>>();
            result.push_str(&format!(" (location {location}: {}", names.join(", ")));
            if self.delta_exception(MapSection::E) {
                result.push_str(" except Nile Delta");
            }
            result.push_str("); normal elsewhere");
        }
        result
    }
}

fn classify(turn: u16, roll: u32) -> Condition {
    use Condition::*;
    // Fall: September III–December II. Winter starts December III (GT13).
    match (turn, roll) {
        (1..=12, ..=35) | (13..=20, ..=52) => Normal,
        (1..=12, ..=54) => Hot,
        (1..=12, ..=61) => Sandstorm,
        _ => Rainstorm,
    }
}

pub fn determine(at: Calendar, rng: &mut RecordedRng) -> Result<Weather, &'static str> {
    let turn = at.game_turn();
    if turn > 20 {
        return Err("weather is limited to §60 turns 1–20");
    }
    let mut die = || {
        rng.bounded(NonZeroU32::new(6).unwrap())
            .map(|value| value + 1)
            .map_err(|_| "weather RNG exhausted")
    };
    let roll = 10 * die()? + die()?;
    let condition = classify(turn, roll);
    let location = match condition {
        Condition::Sandstorm | Condition::Rainstorm => Some(die()?),
        Condition::Normal | Condition::Hot => None,
    };
    Ok(Weather {
        roll,
        condition,
        location,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::official::state::RngState;
    use Condition::*;

    #[test]
    fn fall_and_winter_cutoffs() {
        for turn in [1, 12] {
            assert_eq!(classify(turn, 35), Normal);
            assert_eq!(classify(turn, 36), Hot);
            assert_eq!(classify(turn, 54), Hot);
            assert_eq!(classify(turn, 55), Sandstorm);
            assert_eq!(classify(turn, 61), Sandstorm);
            assert_eq!(classify(turn, 62), Rainstorm);
        }
        for turn in [13, 20] {
            assert_eq!(classify(turn, 52), Normal);
            assert_eq!(classify(turn, 53), Rainstorm);
            assert_eq!(classify(turn, 66), Rainstorm);
        }
    }

    #[test]
    fn storms_adjust_marches_only_in_affected_sections() {
        let mut weather = Weather {
            roll: 55,
            condition: Sandstorm,
            location: Some(3),
        };
        assert_eq!(weather.march_halves(MapSection::C, 4), Ok(4));
        assert_eq!(weather.march_halves(MapSection::D, 4), Ok(8));
        assert!(weather.march_halves(MapSection::E, 4).is_err());
        weather.condition = Rainstorm;
        assert_eq!(weather.march_halves(MapSection::D, 1), Ok(2));
        assert_eq!(weather.march_halves(MapSection::D, 4), Ok(4));
        assert_eq!(weather.march_halves(MapSection::C, 1), Ok(1));
    }

    #[test]
    fn construction_stops_only_in_storm_regions() {
        for (i, blocked) in ["AB", "CD", "DE", "BC", "BD", "BCD"].iter().enumerate() {
            for (roll, condition) in [(55, Sandstorm), (62, Rainstorm)] {
                let weather = Weather {
                    roll,
                    condition,
                    location: Some(i as u32 + 1),
                };
                for section in MapSection::ALL {
                    assert_eq!(
                        weather.construction_allowed(section),
                        !blocked.contains(&section.to_string())
                    );
                }
                assert_eq!(
                    weather.summary().contains("except Nile Delta"),
                    condition == Sandstorm && *blocked == "DE"
                );
            }
        }
    }

    #[test]
    fn independent_ordered_dice_and_conditional_location() {
        let mut rng = RecordedRng::new(&RngState {
            seed: [0; 32],
            word_position: 0,
        });
        for turn in 1..=20 {
            for stage in 1..=3 {
                let start = rng.draws().len();
                let weather = determine(Calendar::new(turn, stage).unwrap(), &mut rng).unwrap();
                let dice: Vec<_> = rng.draws()[start..]
                    .iter()
                    .filter(|word| word.value >= 4)
                    .map(|word| word.value % 6 + 1)
                    .collect();
                assert_eq!(weather.roll, 10 * dice[0] + dice[1]);
                assert_eq!(weather.condition, classify(turn, weather.roll));
                assert_eq!(weather.location, dice.get(2).copied());
                if matches!(weather.condition, Normal | Hot) {
                    assert_eq!(dice.len(), 2);
                    assert!(MapSection::ALL
                        .into_iter()
                        .all(|s| weather.construction_allowed(s)));
                } else {
                    assert_eq!(dice.len(), 3);
                }
            }
        }
        let end = rng.draws().len();
        assert!(determine(Calendar::new(21, 1).unwrap(), &mut rng).is_err());
        assert_eq!(rng.draws().len(), end);
    }
}
