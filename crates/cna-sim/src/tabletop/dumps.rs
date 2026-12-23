//! Fixed on-map fuel only (§§60.34, 60.44). The Tripoli box, mobile supply,
//! player-placed dumps and airfield allocations stay on the players' sheets.
use super::{fuel, FuelPoints, Game, HexId, Side};

#[derive(Clone, Debug, PartialEq)]
pub struct Dump {
    pub name: &'static str,
    pub hex: HexId,
    pub side: Side,
    pub fuel: FuelPoints,
}

pub(super) fn initial() -> Vec<Dump> {
    use Side::*;
    [
        (Axis, "Tobruk", "C4807", 2000),
        (Axis, "Bardia", "C4321", 1000),
        (Axis, "Benghazi", "A4827", 250),
        (Axis, "Derna", "B5925", 250),
        (Axis, "Saharan dump", "C0716", 50),
        (Commonwealth, "Mersa Matruh", "D3714", 3000),
        (Commonwealth, "Sidi Barrani", "C4131", 500),
    ]
    .into_iter()
    .map(|(side, name, hex, amount)| Dump {
        name,
        side,
        hex: hex.parse().unwrap(),
        fuel: FuelPoints::whole(amount),
    })
    .collect()
}

impl Game {
    pub fn local_dump(&self, hex: HexId) -> Option<&Dump> {
        self.dumps
            .iter()
            .find(|d| d.hex == hex && d.side == self.active)
    }

    pub(super) fn evaporate_dumps(
        &mut self,
        period: fuel::LossPeriod,
    ) -> Result<String, &'static str> {
        let mut lost = 0;
        for dump in &mut self.dumps {
            lost += fuel::evaporate(
                &mut dump.fuel,
                dump.side,
                self.calendar,
                period,
                fuel::FuelStorage::OnMap,
            )
            .map_err(|_| "Cannot represent fuel remaining after evaporation.")?
            .0
            .numerator;
        }
        Ok(if lost == 0 {
            String::new()
        } else {
            let cause = match period {
                fuel::LossPeriod::Weekly => "Weekly evaporation and spillage",
                fuel::LossPeriod::HotWeather => "Hot weather",
            };
            format!(" §49.3 {cause}: fixed dumps lost {lost} fuel.")
        })
    }
}
