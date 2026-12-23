//! Local, open-information rulebook play. Orders are player adjudications, not
//! certified movement/combat. No sandbox statistics or historical setup defaults.
//! Saves contain the starting position and orders; loading replays every order.
use crate::official::{
    fuel,
    initiative::InitiativeRatings,
    rng::RecordedRng,
    state::{Calendar, FuelPoints, Mode, RngState, Side, Supplies, ToePoints},
    strength::Allocation,
    weather::{self, Weather},
};
use cna_map::{geometry, hex::HexId};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

pub mod armor;
pub mod assault;
pub mod barrage;
pub mod campaign;
pub mod dumps;
pub mod italy;
pub mod march;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub id: usize,
    pub identity: String,
    pub side: Side,
    pub hex: HexId,
    pub supplies: Option<Supplies>,
    pub eliminated: bool,
    pub dug_in: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<italy::Scenario>,
    pub calendar: Calendar,
    pub first: Side,
    pub pieces: Vec<Piece>,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementFuel {
    pub cp: crate::contract::route::Points,
    pub toe: ToePoints,
    pub rate: FuelPoints,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_dump: bool,
}

impl MovementFuel {
    pub fn cost(self) -> Result<FuelPoints, &'static str> {
        if self.cp.numerator == 0 || self.toe.0.numerator == 0 || self.rate.0.numerator == 0 {
            return Err("Enter positive CP, TOE and fuel rate for motorized movement.");
        }
        fuel::consumption(
            self.toe,
            self.rate,
            fuel::FuelAction::Movement { cp: self.cp },
            fuel::FuelBasis::StartedFiveCpGroups,
        )
        .map_err(|_| "Movement fuel exceeds ledger precision.")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    March {
        route: march::Route,
        note: String,
    },
    Barrage {
        salvo: barrage::Salvo,
        note: String,
    },
    AntiArmor {
        attacker: armor::Force,
        defender: armor::Force,
        shift: u8,
    },
    Assault {
        attacker: assault::Infantry,
        defender: assault::Infantry,
        defense: assault::Defense,
        shift: i8,
    },
    CombinedAssault {
        attackers: Vec<assault::Unit>,
        defenders: Vec<assault::Unit>,
        defense: assault::Defense,
        shift: i8,
    },
    Retreat {
        path: Vec<HexId>,
        surface: march::Surface,
        major_city: bool,
    },
    EndCombat {},
    Move {
        id: usize,
        to: HexId,
        fuel: Option<FuelPoints>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        movement: Option<MovementFuel>,
        note: String,
    },
    Combat {
        attacker: usize,
        defender: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        allocation: Option<Allocation>,
        attacker_lost: bool,
        defender_lost: bool,
        note: String,
    },
    Supplies {
        id: usize,
        supplies: Supplies,
        note: String,
    },
    DigIn {
        id: usize,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        delta: bool,
        note: String,
    },
    Roll {},
    EndTurn {
        note: String,
    },
    /// Initiative and all pre-operation phases are adjudicated off-board.
    BeginStage {
        first: Side,
        note: String,
    },
    Campaign {
        claim: campaign::Claim,
        note: String,
    },
    Concede {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    schema: u8,
    setup: Setup,
    orders: Vec<Order>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    save: Save,
    pub pieces: Vec<Piece>,
    pub calendar: Calendar,
    pub active: Side,
    pub initiative: Option<Side>,
    pub weather: Option<Weather>,
    pub dumps: Vec<dumps::Dump>,
    pub march: march::State,
    pub barrage: barrage::State,
    armor_targets: BTreeMap<HexId, usize>,
    pub assault: assault::State,
    pub in_combat: bool,
    first: Side,
    pub awaiting_stage: bool,
    pub winner: Option<Side>,
    pub result: Option<campaign::ResultSummary>,
    pub log: Vec<String>,
    rng: RngState,
}

pub fn quantity(p: crate::contract::route::Points) -> String {
    if p.denominator.get() == 1 {
        p.numerator.to_string()
    } else {
        format!("{}/{}", p.numerator, p.denominator)
    }
}

pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Axis => "Axis",
        Side::Commonwealth => "Commonwealth",
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Axis => Side::Commonwealth,
        Side::Commonwealth => Side::Axis,
    }
}

fn note(value: &str) -> Result<(), &'static str> {
    if value.trim().is_empty() || value.len() > 2000 {
        Err("Record the rulebook adjudication (1–2000 characters).")
    } else {
        Ok(())
    }
}

impl Game {
    pub fn new(setup: Setup) -> Result<Self, &'static str> {
        note(&setup.name)?;
        if setup.scenario.is_some()
            && (setup.calendar != Calendar::new(1, 1)? || setup.mode.is_none())
        {
            return Err("Italian scenarios require a rules mode and start at turn 1, stage 1.");
        }
        let mut ids = BTreeSet::new();
        if setup.pieces.len() > 2000
            || setup.pieces.iter().any(|p| {
                !ids.insert(p.id)
                    || p.identity.trim().is_empty()
                    || p.identity.len() > 200
                    || !geometry::contains_hex(p.hex)
                    || p.eliminated
            })
        {
            return Err("Setup requires distinct, identified counters inside mapped sections.");
        }
        if ![Side::Axis, Side::Commonwealth]
            .iter()
            .all(|side| setup.pieces.iter().any(|p| p.side == *side))
        {
            return Err("Place at least one Axis and one Commonwealth counter before starting.");
        }
        let mut seed = [0; 32];
        seed[..4].copy_from_slice(&setup.seed.to_le_bytes());
        let mut game = Self {
            pieces: setup.pieces.clone(),
            calendar: setup.calendar,
            active: setup.first,
            initiative: setup.scenario.map(|_| Side::Axis),
            weather: None,
            dumps: Vec::new(),
            march: march::State::default(),
            barrage: barrage::State::default(),
            armor_targets: BTreeMap::new(),
            assault: assault::State::default(),
            in_combat: false,
            first: setup.first,
            awaiting_stage: false,
            winner: None,
            result: None,
            log: vec![match setup.scenario {
                Some(s) => format!("{} · §60.6 Italy has initiative for turn 1. {} acts first.", s.title(), side_name(setup.first)),
                None => format!("{} — rulebook hot-seat; player deployment, no automatic scenario certification.", setup.name),
            }],
            rng: RngState {
                seed,
                word_position: 0,
            },
            save: Save {
                schema: 1,
                setup,
                orders: Vec::new(),
            },
        };
        if game.scenario().is_some() {
            if game.detailed_logistics() {
                game.dumps = dumps::initial();
            }
            let report = game.roll_weather()?;
            game.log.push(report);
        }
        Ok(game)
    }

    pub fn scenario(&self) -> Option<italy::Scenario> {
        self.save.setup.scenario
    }

    fn roll_weather(&mut self) -> Result<String, &'static str> {
        let mut rng = RecordedRng::new(&self.rng);
        let weather = weather::determine(self.calendar, &mut rng)?;
        self.rng = rng.state().clone();
        let mut report = weather.summary();
        if weather.is_hot() {
            report.push_str(&self.evaporate_dumps(fuel::LossPeriod::HotWeather)?);
        }
        self.weather = Some(weather);
        Ok(report)
    }

    fn die(&mut self) -> Result<u8, &'static str> {
        let mut rng = RecordedRng::new(&self.rng);
        let roll = rng
            .bounded(NonZeroU32::new(6).unwrap())
            .map_err(|_| "Dice stream exhausted.")?;
        self.rng = rng.state().clone();
        Ok(roll as u8 + 1)
    }

    // §60 ends before the German intervention. Roll once per new week before
    // the winner declares who goes first, never on opening or closing a dialog.
    fn italian_initiative(&mut self) -> Result<String, &'static str> {
        let ratings = InitiativeRatings {
            axis: 1,
            commonwealth: 3,
        };
        let mut report = format!("Turn {} initiative: ", self.calendar.game_turn() + 1);
        loop {
            let a = self.die()?;
            let c = self.die()?;
            report.push_str(&format!("Italy {a}+1 vs Commonwealth {c}+3. "));
            if let Some(side) = ratings
                .winner(a, c)
                .map_err(|_| "Invalid initiative dice.")?
            {
                self.initiative = Some(side);
                report.push_str(&format!("{} chooses the order.", side_name(side)));
                return Ok(report);
            }
            report.push_str("Tie; reroll. ");
        }
    }

    pub fn name(&self) -> &str {
        &self.save.setup.name
    }

    pub fn mode(&self) -> Option<Mode> {
        self.save.setup.mode
    }

    pub fn detailed_logistics(&self) -> bool {
        matches!(
            self.mode(),
            Some(Mode::Detailed | Mode::DetailedLogisticsAbstractAir58)
        )
    }

    /// Validate on a working copy: a rejected order changes neither state nor dice.
    pub fn apply(&mut self, order: Order) -> Result<(), &'static str> {
        if self.save.orders.len() >= 10000 {
            return Err("Session order limit reached; export this game.");
        }
        let mut next = self.clone();
        next.record(order)?;
        if next.save().len() > 4_000_000 {
            return Err("Session save limit reached; export this game.");
        }
        *self = next;
        Ok(())
    }

    fn record(&mut self, order: Order) -> Result<(), &'static str> {
        let prefix = format!(
            "Turn {} / Stage {} · {}",
            self.calendar.game_turn(),
            self.calendar.operations_stage(),
            side_name(self.active)
        );
        let message = self.execute(&order)?;
        self.log.push(format!("{prefix}: {message}"));
        self.save.orders.push(order);
        Ok(())
    }

    fn own(&mut self, id: usize) -> Result<&mut Piece, &'static str> {
        self.pieces
            .iter_mut()
            .find(|p| p.id == id && p.side == self.active && !p.eliminated)
            .ok_or("Select a surviving counter belonging to the active player.")
    }

    fn execute(&mut self, order: &Order) -> Result<String, &'static str> {
        if self.finished() {
            return Err("This game has ended.");
        }
        if self.assault.pending.is_some() && !matches!(order, Order::Retreat { .. }) {
            return Err("Resolve the defender’s retreat or stand before any further orders.");
        }
        if self.awaiting_stage
            && !matches!(
                order,
                Order::BeginStage { .. } | Order::Campaign { .. } | Order::Concede {}
            )
        {
            return Err(
                "Resolve initiative, weather and the other rulebook phases before the next stage.",
            );
        }
        match order {
            Order::Assault {
                attacker,
                defender,
                defense,
                shift,
            } => self.close_assault(
                &[(*attacker).into()],
                &[(*defender).into()],
                *defense,
                *shift,
            ),
            Order::CombinedAssault {
                attackers,
                defenders,
                defense,
                shift,
            } => self.close_assault(attackers, defenders, *defense, *shift),
            Order::Retreat {
                path,
                surface,
                major_city,
            } => self.retreat(path, *surface, *major_city),
            Order::Barrage { .. } | Order::AntiArmor { .. } if self.assault.started() => {
                Err("Resolve artillery and anti-armor fire before close assaults.")
            }
            Order::March { route, .. } if self.assault.engaged(route.id) => {
                Err("Use Move to adjudicate the cost of breaking engagement (§8.6).")
            }
            Order::March { .. } | Order::Move { .. } if self.in_combat => {
                Err("End the combat segment before moving again.")
            }
            Order::March {
                route,
                note: reason,
            } => {
                note(reason)?;
                Ok(format!("{} {reason}", self.march(route)?))
            }
            Order::Barrage {
                salvo,
                note: reason,
            } => {
                note(reason)?;
                if !self.armor_targets.is_empty() {
                    return Err("Resolve barrages before anti-armor fire.");
                }
                let result = self.resolve_barrage(salvo)?;
                self.in_combat = true;
                Ok(format!("{result} {reason}"))
            }
            Order::AntiArmor {
                attacker,
                defender,
                shift,
            } => self.anti_armor(*attacker, *defender, *shift),
            Order::EndCombat {} => {
                if !self.in_combat {
                    return Err("No open combat segment.");
                }
                self.end_segment();
                Ok("Combat segment ended. Artillery pins cleared.".into())
            }
            Order::Move {
                id,
                to,
                fuel: cost,
                movement,
                note: reason,
            } => {
                note(reason)?;
                let cost = match movement {
                    Some(_) if !self.detailed_logistics() => {
                        return Err("§49 requires detailed logistics.")
                    }
                    Some(_) if cost.is_some() => {
                        return Err("Use either §49 or a manual fuel cost, not both.")
                    }
                    Some(terms) => Some(terms.cost()?),
                    None => *cost,
                };
                if !geometry::contains_hex(*to) {
                    return Err("Destination is outside mapped section geometry.");
                }
                let from = self.own(*id)?.hex;
                if from == *to {
                    return Err("Choose a different destination.");
                }
                let mut source = "unit ledger";
                if let Some(cost) = cost {
                    let stock = if movement.is_some_and(|m| m.from_dump) {
                        let dump = self
                            .dumps
                            .iter_mut()
                            .find(|d| d.side == self.active && d.hex == from)
                            .ok_or("No friendly fuel dump in the starting hex.")?;
                        source = dump.name;
                        &mut dump.fuel
                    } else {
                        &mut self
                            .own(*id)?
                            .supplies
                            .as_mut()
                            .ok_or("Record starting supplies before debiting fuel.")?
                            .fuel
                    };
                    fuel::draw(stock, cost)
                        .map_err(|_| "Insufficient fuel for this adjudicated move.")?;
                }
                let piece = self.own(*id)?;
                piece.hex = *to;
                piece.dug_in = false;
                self.assault.disengage(*id);
                let debit = match (movement, cost) {
                    (Some(_), Some(FuelPoints(p))) => {
                        format!("§49.13: debited {} fuel from {source}. ", quantity(p))
                    }
                    _ => String::new(),
                };
                Ok(format!(
                    "Counter {id}: {from} → {to}. {debit}Player-adjudicated route: {reason}"
                ))
            }
            Order::Combat {
                attacker,
                defender,
                allocation,
                attacker_lost,
                defender_lost,
                note: reason,
            } => {
                note(reason)?;
                let strength = match allocation {
                    Some(terms) => format!("{}; ", terms.summary()?),
                    None => String::new(),
                };
                self.own(*attacker)?;
                let target = self
                    .pieces
                    .iter_mut()
                    .find(|p| p.id == *defender && p.side != self.active && !p.eliminated)
                    .ok_or("Choose a surviving enemy counter.")?;
                target.eliminated = *defender_lost;
                self.own(*attacker)?.eliminated = *attacker_lost;
                if *attacker_lost {
                    self.assault.disengage(*attacker);
                }
                if *defender_lost {
                    self.assault.disengage(*defender);
                }
                Ok(format!("Combat {attacker} → {defender}: {strength}attacker eliminated={attacker_lost}, defender eliminated={defender_lost}. Player-adjudicated result: {reason}"))
            }
            Order::Supplies {
                id,
                supplies,
                note: reason,
            } => {
                note(reason)?;
                self.own(*id)?.supplies = Some(*supplies);
                Ok(format!(
                    "Counter {id}: supply ledger updated by player adjudication: {reason}"
                ))
            }
            Order::DigIn {
                id,
                delta,
                note: reason,
            } => {
                note(reason)?;
                let section = self.own(*id)?.hex.section();
                if self.weather.as_ref().is_some_and(|w| {
                    !w.construction_allowed(section) && !(*delta && w.delta_exception(section))
                }) {
                    return Err("Storms prevent construction in this section (§29).");
                }
                self.own(*id)?.dug_in = true;
                Ok(format!(
                    "Counter {id}: construction recorded; no automatic combat modifier. {reason}"
                ))
            }
            Order::Roll {} => {
                let roll = self.die()?;
                Ok(format!(
                    "D6 = {roll} (recorded ChaCha8 roll; no automatic combat resolution)."
                ))
            }
            Order::EndTurn { note: reason } => {
                note(reason)?;
                self.end_segment();
                self.march.end_portion();
                if self.active == self.first {
                    self.active = other(self.active);
                } else {
                    self.awaiting_stage = true;
                    self.assault = assault::State::default();
                    if self.scenario().is_some() && self.calendar.operations_stage() == 3 {
                        let losses = self.evaporate_dumps(fuel::LossPeriod::Weekly)?;
                        let initiative = if self.ready_to_score() {
                            String::new()
                        } else {
                            self.italian_initiative()?
                        };
                        return Ok(format!(
                            "Player portion completed: {reason}.{losses} {initiative}"
                        ));
                    }
                }
                Ok(format!(
                    "Player portion completed; phases adjudicated: {reason}"
                ))
            }
            Order::BeginStage {
                first,
                note: reason,
            } => {
                note(reason)?;
                if !self.awaiting_stage {
                    return Err("Both players must finish before advancing the stage.");
                }
                if self.ready_to_score() {
                    return Err("The final stage has ended. Record the result.");
                }
                self.calendar = self
                    .calendar
                    .next_operations_stage()
                    .ok_or("The campaign calendar has ended. Score the campaign.")?;
                self.first = *first;
                self.active = *first;
                self.awaiting_stage = false;
                if self.scenario().is_some() {
                    return Ok(format!(
                        "Turn {} stage {} · {} first. {} {reason}",
                        self.calendar.game_turn(),
                        self.calendar.operations_stage(),
                        side_name(*first),
                        self.roll_weather()?
                    ));
                }
                Ok(format!("Next stage begins, {} first. Player-adjudicated initiative and preliminary phases: {reason}", side_name(*first)))
            }
            Order::Campaign {
                claim,
                note: reason,
            } => {
                note(reason)?;
                let result = self.resolve(claim)?;
                let message = format!("{} · {} {reason}", result.title, result.detail);
                self.winner = result.winner;
                self.result = Some(result);
                Ok(message)
            }
            Order::Concede {} => {
                self.winner = Some(other(self.active));
                Ok(format!(
                    "Conceded. {} wins by concession, not an automated scenario victory check.",
                    side_name(other(self.active))
                ))
            }
        }
    }

    fn end_segment(&mut self) {
        self.barrage.end_segment();
        self.armor_targets.clear();
        self.assault.end_segment();
        self.in_combat = false;
    }

    pub fn save(&self) -> String {
        serde_json::to_string(&self.save).expect("serializable session")
    }

    pub fn load(json: &str) -> Result<Self, &'static str> {
        if json.len() > 4_000_000 {
            return Err("Save exceeds 4 MB.");
        }
        let save: Save =
            serde_json::from_str(json).map_err(|_| "Invalid rulebook session save.")?;
        if save.schema != 1 || save.orders.len() > 10000 {
            return Err("Unsupported save version or order count.");
        }
        let mut game = Self::new(save.setup)?;
        for order in save.orders {
            // This position is not installed until the entire replay succeeds.
            game.record(order)?;
        }
        Ok(game)
    }
}
