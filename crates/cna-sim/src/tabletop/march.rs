//! Voluntary ground movement only. Submitting a March certifies a
//! traversable route with no extra costs or stops (including §§8.14–15, 8.23,
//! 8.34 and 10). Counter locations alone cannot establish zones of control.
//! The ledger counts marches this portion, not combat or reaction CP (§6.14).
use super::{quantity, FuelPoints, Game, MovementFuel, Order, Side, ToePoints};
use crate::contract::route::Points;
use cna_map::{
    geometry,
    hex::{Direction, HexId, MapSection},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, num::NonZeroU32};

mod recognition;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// Re-evaluate each crossing from the bundled section-local surveys.
    Map,
    Clear,
    Road,
    /// Connected track over clear terrain only: §8.37 erratum, TEC note 8.
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub toe: ToePoints,
    pub rate: FuelPoints,
    pub from_dump: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub id: usize,
    /// Entered hexes, excluding the starting position.
    pub path: Vec<HexId>,
    pub surface: Surface,
    pub cpa: u16,
    /// Player-reported current level, including any prior disorganization.
    pub cohesion: i16,
    pub fuel: Option<Drive>,
}

#[derive(Clone, Debug, PartialEq)]
struct Record {
    cpa: u16,
    half_cp: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State(BTreeMap<usize, Record>);

pub(super) fn points(halves: u32) -> Points {
    if halves.is_multiple_of(2) {
        Points {
            numerator: halves / 2,
            denominator: NonZeroU32::MIN,
        }
    } else {
        Points {
            numerator: halves,
            denominator: NonZeroU32::new(2).unwrap(),
        }
    }
}

impl State {
    pub fn spent(&self, id: usize) -> Points {
        points(self.0.get(&id).map_or(0, |r| r.half_cp))
    }

    pub(super) fn end_portion(&mut self) {
        self.0.clear();
    }
}

impl Game {
    fn adjusted_step(&self, hex: HexId, step: u32) -> Result<u32, &'static str> {
        self.weather
            .as_ref()
            .map_or(Ok(step), |w| w.march_halves(hex.section(), step))
    }

    // Return both the route cost and its final step, in half CP. Cohesion
    // is checked immediately before that step, not against an average cost.
    pub(super) fn march_halves(&self, route: &Route) -> Result<(u32, u32), &'static str> {
        if route.path.is_empty() {
            return Err("Enter at least one hex after the origin.");
        }
        if route.cpa == 0 || !(-25..=10).contains(&route.cohesion) {
            return Err(
                "§§6.11, 6.23, 8.17: movement requires positive CPA and cohesion −25 to +10.",
            );
        }
        let mut at = self
            .pieces
            .iter()
            .find(|p| p.id == route.id)
            .ok_or("Select a counter to march.")?
            .hex;
        let mut total = 0u32;
        let mut last = 0;
        for &next in &route.path {
            last = match route.surface {
                Surface::Map => self.map_step(at, next, route.cpa).1?,
                Surface::Clear => self.adjusted_step(next, 4)?,
                Surface::Road if route.cpa > 10 => self.adjusted_step(next, 1)?,
                Surface::Road | Surface::Track => self.adjusted_step(next, 2)?,
            };
            total = total
                .checked_add(last)
                .ok_or("Route cost exceeds ledger precision.")?;
            at = next;
        }
        Ok((total, last))
    }

    pub fn march_cost(&self, route: &Route) -> Result<Points, &'static str> {
        self.march_halves(route).map(|(total, _)| points(total))
    }

    pub(super) fn march(&mut self, route: &Route) -> Result<String, &'static str> {
        let id = route.id;
        let mut at = self.own(id)?.hex;
        let (halves, step) = self.march_halves(route)?;
        let cpa = route.cpa;
        let previous = self.march.0.get(&id);
        if previous.is_some_and(|r| r.cpa != cpa) {
            return Err("Keep the counter’s CPA fixed throughout this portion.");
        }
        let spent = previous.map_or(0, |r| r.half_cp);
        let total = spent.checked_add(halves).ok_or("March CP overflow.")?;
        if cpa <= 10 && total > 3 * u32::from(cpa) {
            return Err("§8.17: non-motorized movement would exceed 150% of CPA this portion.");
        }
        // §§6.21–26: a single action may reach or pass −26, but the next
        // hex cannot be entered. Earlier DP are already in current cohesion.
        let before_last = total - step;
        let extra = before_last.saturating_sub(spent.max(2 * u32::from(cpa)));
        if i64::from(extra) >= 2 * (26 + i64::from(route.cohesion)) {
            return Err("§8.17: cohesion would reach −26 before the final step.");
        }
        if route.fuel.is_some() != (cpa > 10 && self.detailed_logistics()) {
            return Err("§49 fuel terms are required for detailed motorized marches and forbidden otherwise.");
        }
        for &next in &route.path {
            if next.section() != at.section()
                || !geometry::contains_hex(next)
                || !Direction::ALL
                    .into_iter()
                    .any(|d| at.neighbor(d) == Some(next))
            {
                return Err("§8.13: enter consecutive mapped hexes in one section.");
            }
            // Printed rows increase eastward; odd columns (including A21)
            // are half a row west of even columns with the same row number.
            if self.active == Side::Commonwealth
                && next.section() == MapSection::A
                && next.row() < 9
            {
                return Err("§8.19: Commonwealth land units cannot move west of A2109.");
            }
            if self
                .pieces
                .iter()
                .any(|p| !p.eliminated && p.side != self.active && p.hex == next)
            {
                return Err("§8.13: cannot enter an enemy-occupied hex.");
            }
            at = next;
        }
        let cp = points(halves);
        let message = self.execute(&Order::Move {
            id,
            to: at,
            fuel: None,
            movement: route.fuel.map(|drive| MovementFuel {
                cp,
                toe: drive.toe,
                rate: drive.rate,
                from_dump: drive.from_dump,
            }),
            note: format!(
                "§8 {:?}, {} hex{}, {} CP ({} CP marched this portion).",
                route.surface,
                route.path.len(),
                if route.path.len() == 1 { "" } else { "es" },
                quantity(cp),
                quantity(points(total))
            ),
        })?;
        self.march.0.insert(
            id,
            Record {
                cpa,
                half_cp: total,
            },
        );
        Ok(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabletop::{Calendar, Mode, Piece, Setup, Supplies};

    fn game() -> Game {
        game_at("A1110")
    }

    fn game_at(origin: &str) -> Game {
        let piece = |id, side, hex: &str| Piece {
            id,
            side,
            identity: format!("Counter {id}"),
            hex: hex.parse().unwrap(),
            supplies: Some(Supplies {
                fuel: FuelPoints::whole(5),
                ..Supplies::default()
            }),
            eliminated: false,
            dug_in: true,
        };
        Game::new(Setup {
            name: "March".into(),
            calendar: Calendar::new(1, 1).unwrap(),
            mode: Some(Mode::Detailed),
            scenario: None,
            first: Side::Commonwealth,
            pieces: vec![
                piece(7, Side::Commonwealth, origin),
                piece(8, Side::Axis, "A1114"),
            ],
            seed: 1,
        })
        .unwrap()
    }

    fn route(path: &[&str]) -> Route {
        Route {
            id: 7,
            path: path.iter().map(|h| h.parse().unwrap()).collect(),
            surface: Surface::Clear,
            cpa: 8,
            cohesion: 0,
            fuel: None,
        }
    }

    fn submit(game: &mut Game, route: Route) -> Result<(), &'static str> {
        game.apply(Order::March {
            route,
            note: "Confirmed normal conditions.".into(),
        })
    }

    #[test]
    fn mapped_tracks_charge_the_entered_hex_in_either_direction_and_replay() {
        let mut g = game_at("D1027");
        let mut r = route(&["D1028", "D1029"]);
        r.surface = Surface::Map;
        // Desert and Clear on connected track, not two flat 1 CP steps.
        assert_eq!(g.march_halves(&r), Ok((5, 2)));
        submit(&mut g, r).unwrap();
        let mut back = route(&["D1028"]);
        back.surface = Surface::Map;
        submit(&mut g, back).unwrap();
        assert_eq!(quantity(g.march.spent(7)), "4");
        assert_eq!(Game::load(&g.save()).unwrap(), g);
    }

    #[test]
    fn mapped_costs_require_the_actual_shared_side_for_a_discount() {
        let g = game();
        let step = |from: &str, to: &str, cpa| {
            g.map_step(from.parse().unwrap(), to.parse().unwrap(), cpa)
                .1
        };
        assert_eq!(step("A1110", "A1111", 8), Ok(6)); // Rough
        assert_eq!(step("A1110", "A1111", 20), Ok(8));
        assert_eq!(step("A1114", "A1115", 8), Ok(3)); // Rough via track
        assert_eq!(step("A1809", "A1810", 8), Ok(3)); // Track halves Clear + Wadi
        assert_eq!(step("A1809", "A1810", 20), Ok(6));
        assert_eq!(step("B5607", "B5608", 8), Ok(2)); // Road
        assert_eq!(step("B5607", "B5608", 20), Ok(1));
        assert!(step("B5608", "B5607", 20).is_err()); // Conflicting terrain
    }

    #[test]
    fn unknown_or_disconnected_map_steps_do_not_fall_back_to_manual_clear() {
        for (origin, path) in [
            ("C4020", &["C4021"][..]),      // Sollum road, unknown terrain
            ("C4019", &["C4020"]),          // Track and unresolved construction
            ("C3919", &["C3920", "C3921"]), // Unresolved second crossing
            ("D1027", &["D1029"]),
            ("D1027", &["E1028"]),
        ] {
            let mut g = game_at(origin);
            let mut r = route(path);
            r.surface = Surface::Map;
            assert!(g.march_cost(&r).is_err());
            assert!(submit(&mut g, r).is_err());
            assert_eq!(g, game_at(origin));
        }
        let mut g = game_at("C4020");
        submit(&mut g, route(&["C4021"])).unwrap();
        assert_eq!(g.march.spent(7), points(4));
    }

    #[test]
    fn checks_intermediate_hexes_and_allows_marble_arch() {
        let mut g = game();
        for path in [
            &[][..],
            &["A1112"],
            &["A1111", "B1112"],
            &["A1109", "A1108", "A1109"],
            &["A1111", "A1112", "A1113", "A1114", "A1115"],
        ] {
            assert!(submit(&mut g, route(path)).is_err());
            assert_eq!(g, game());
        }
        submit(&mut g, route(&["A1109"])).unwrap();
        assert_eq!(quantity(g.march.spent(7)), "2");
    }

    #[test]
    fn cap_survives_replay_and_cannot_be_reset_by_changing_cpa() {
        let mut g = game();
        submit(&mut g, route(&["A1111", "A1112", "A1113"])).unwrap();
        submit(&mut g, route(&["A1112", "A1111", "A1110"])).unwrap();
        let mut g = Game::load(&g.save()).unwrap();
        assert_eq!(quantity(g.march.spent(7)), "12");
        let mut next = route(&["A1111"]);
        next.surface = Surface::Track;
        assert_eq!(quantity(g.march_cost(&next).unwrap()), "1");
        assert!(submit(&mut g, next.clone()).is_err());
        next.cpa = 10;
        assert!(submit(&mut g, next).is_err());
        g.apply(Order::EndTurn {
            note: "Done".into(),
        })
        .unwrap();
        assert_eq!(g.march.spent(7), points(0));
    }

    #[test]
    fn motorized_road_uses_exact_halves_and_charges_once_per_route() {
        let mut g = game();
        let mut r = route(&["A1111", "A1112", "A1113"]);
        r.surface = Surface::Road;
        assert_eq!(quantity(g.march_cost(&r).unwrap()), "3");
        r.cpa = 20;
        assert_eq!(quantity(g.march_cost(&r).unwrap()), "3/2");
        assert!(submit(&mut g, r.clone()).is_err());
        r.fuel = Some(Drive {
            toe: ToePoints::whole(2),
            rate: FuelPoints::whole(1),
            from_dump: false,
        });
        submit(&mut g, r).unwrap();
        assert_eq!(g.pieces[0].supplies.unwrap().fuel, FuelPoints::whole(3));
        assert!(!g.pieces[0].dug_in);
        assert_eq!(quantity(g.march.spent(7)), "3/2");
        assert_eq!(Game::load(&g.save()).unwrap(), g);
    }

    #[test]
    fn cohesion_can_reach_minus_26_only_on_the_last_step() {
        let mut g = game();
        let mut r = route(&["A1111", "A1112", "A1113", "A1112", "A1111", "A1110"]);
        r.cohesion = -25;
        assert!(submit(&mut g, r.clone()).is_err());
        r.path.pop();
        submit(&mut g, r).unwrap();
        let mut next = route(&["A1110"]);
        next.cohesion = -26;
        assert!(submit(&mut g, next).is_err());
    }
}
