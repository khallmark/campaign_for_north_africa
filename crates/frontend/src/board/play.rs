//! Rulebook hot-seat bridge. The authoritative position lives in `tabletop::Game`;
//! Board counters are its render projection, never a second editable game state.
use super::{Board, Counter};
use crate::{document, view::escape};
use cna_sim::{
    contract::route::Points,
    official::state::{
        AmmunitionPoints, Calendar, FuelPoints, Mode, Side, StoresPoints, Supplies, ToePoints,
        WaterPoints,
    },
    tabletop::{italy::Scenario, quantity, side_name, Game, MovementFuel, Order, Piece, Setup},
};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

pub(super) mod assault;
mod combat;
mod deployment;
pub(super) mod orders;
pub(super) use combat::preview;
mod victory;

const MODES: [(Mode, &str); 4] = [
    (Mode::Detailed, "Detailed logistics and air"),
    (
        Mode::DetailedLogisticsAbstractAir58,
        "Detailed logistics, abstract air (§58)",
    ),
    (Mode::Abstract32, "Abstract logistics and air (§32)"),
    (Mode::Abstract47, "Abstract logistics, detailed air (§47)"),
];

const SAVE_KEY: &str = "cna-rulebook-session-v1";
const LIMITS: &str = "Pass this browser between players. Both can see all orders. Confirm terrain, reactions, combat eligibility, supply routes and remaining phases with the rulebook. Keep private information out of notes.";

fn input(id: &str) -> String {
    document()
        .get_element_by_id(id)
        .unwrap()
        .unchecked_into::<HtmlInputElement>()
        .value()
}
fn text(id: &str) -> String {
    document()
        .get_element_by_id(id)
        .unwrap()
        .unchecked_into::<HtmlTextAreaElement>()
        .value()
}
fn selection(id: &str) -> String {
    document()
        .get_element_by_id(id)
        .unwrap()
        .unchecked_into::<HtmlSelectElement>()
        .value()
}
fn first() -> Side {
    match selection("play-first").as_str() {
        "axis" => Side::Axis,
        _ => Side::Commonwealth,
    }
}
fn points(value: &str) -> Result<Points, &'static str> {
    let (n, d) = value.trim().split_once('/').unwrap_or((value.trim(), "1"));
    let error = "Use nonnegative whole points or a fraction, such as 3/2.";
    Ok(Points {
        numerator: n.parse().map_err(|_| error)?,
        denominator: d.parse().map_err(|_| error)?,
    })
}
fn field(id: &str, label: &str, value: &str) -> String {
    format!(
        r#"<label>{label}<input id="{id}" value="{}" /></label>"#,
        escape(value)
    )
}
fn movement() -> Result<Option<MovementFuel>, &'static str> {
    if document().get_element_by_id("drive-cp").is_none() {
        return Ok(None);
    }
    let terms = ["drive-cp", "drive-toe", "drive-rate"].map(input);
    let from_dump = document()
        .get_element_by_id("drive-dump")
        .is_some_and(|e| e.unchecked_into::<HtmlInputElement>().checked());
    if !from_dump && terms.iter().all(|v| v.trim().is_empty()) {
        return Ok(None);
    }
    if terms.iter().any(|v| v.trim().is_empty()) {
        return Err("Enter CP, TOE and rate together.");
    }
    Ok(Some(MovementFuel {
        cp: points(&terms[0])?,
        toe: ToePoints(points(&terms[1])?),
        rate: FuelPoints(points(&terms[2])?),
        from_dump,
    }))
}

pub(super) fn preview_fuel() {
    let label = match movement().and_then(|m| m.map(MovementFuel::cost).transpose()) {
        Ok(Some(cost)) => format!("Fuel required: {}", quantity(cost.0)),
        Ok(None) => String::new(),
        Err(e) => e.into(),
    };
    document()
        .get_element_by_id("drive-preview")
        .unwrap()
        .set_text_content(Some(&label));
}

fn first_field() -> &'static str {
    r#"<label>First player (adjudicated initiative)<select id="play-first"><option value="axis">Axis</option><option value="commonwealth">Commonwealth</option></select></label>"#
}
fn note_field() -> &'static str {
    r#"<label>Rulebook adjudication and costs<textarea id="play-note" maxlength="2000" placeholder="Record the rule reference, costs, reactions and agreed result. Required."></textarea></label>"#
}
fn submit(action: &str, label: &str) -> String {
    format!(
        r#"<p id="play-error" role="alert"></p><div class="dialog-actions"><button data-action="close">Cancel</button><button data-action="{action}" class="primary">{label}</button></div>"#
    )
}

pub(super) fn status(game: &Game) -> String {
    if let Some(result) = &game.result {
        result.title.clone()
    } else if let Some(winner) = game.winner {
        format!("{} wins by concession", side_name(winner))
    } else if let Some(p) = &game.assault.pending {
        format!("{} · retreat or stand", p.origin)
    } else if game.ready_to_score() {
        if game.scenario().is_some() {
            "Scenario complete · score objectives".into()
        } else {
            "Campaign complete · score victory".into()
        }
    } else if game.awaiting_stage {
        "Stage complete · resolve next-stage phases".into()
    } else {
        format!("{} to act · rulebook hot-seat", side_name(game.active))
    }
}

impl Board {
    pub(super) fn play_piece(&self, id: usize) -> Option<&Piece> {
        self.game.as_ref()?.pieces.iter().find(|p| p.id == id)
    }

    pub(super) fn can_order(&self, id: usize) -> bool {
        self.game.as_ref().is_some_and(|game| {
            !game.finished()
                && !game.awaiting_stage
                && game.assault.pending.is_none()
                && game
                    .pieces
                    .iter()
                    .any(|p| p.id == id && p.side == game.active && !p.eliminated)
        })
    }

    fn project_game(&mut self) {
        let game = self.game.as_ref().unwrap();
        self.counters = game
            .pieces
            .iter()
            .map(|p| Counter {
                id: p.id,
                identity: p.identity.clone(),
                hex: (!p.eliminated).then_some(p.hex),
            })
            .collect();
        self.turn = usize::from(game.calendar.game_turn());
        self.stage = usize::from(game.calendar.operations_stage());
        self.placing = false;
        self.message = game.log.last().unwrap().clone();
    }

    fn save_game(&mut self) {
        let save = self.game.as_ref().unwrap().save();
        let saved = web_sys::window()
            .unwrap()
            .local_storage()
            .ok()
            .flatten()
            .is_some_and(|s| s.set_item(SAVE_KEY, &save).is_ok());
        if !saved {
            self.message.push_str(
                " · Browser storage unavailable; export from Play / Save before leaving.",
            );
        }
    }

    fn install_game(&mut self, game: Game) -> Result<(), &'static str> {
        // Save files cannot invent an artwork path, identity or side attribution.
        for piece in &game.pieces {
            let identity = self
                .inventory
                .find(&piece.identity)
                .ok_or("Save references an unknown identity.")?;
            if identity_side(&identity.side)? != piece.side {
                return Err("Save side disagrees with the identity inventory.");
            }
        }
        self.game = Some(game);
        self.selected = None;
        self.project_game();
        self.save_game();
        Ok(())
    }

    pub(super) fn restore_game(&mut self) {
        let saved = web_sys::window()
            .unwrap()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|s| s.get_item(SAVE_KEY).ok().flatten());
        if let Some(saved) = saved {
            match Game::load(&saved).and_then(|game| self.install_game(game)) {
                Ok(()) => {
                    self.message = "Resumed saved rulebook hot-seat game in this browser.".into()
                }
                Err(e) => {
                    self.message =
                        format!("Saved game could not be loaded: {e} Original save was preserved.")
                }
            }
        }
    }

    pub(super) fn clear_game(&mut self) {
        self.game = None;
        if let Some(storage) = web_sys::window().unwrap().local_storage().ok().flatten() {
            let _ = storage.remove_item(SAVE_KEY);
        }
    }

    fn issue(&mut self, order: Order) -> Result<(), &'static str> {
        self.game
            .as_mut()
            .ok_or("Start a game first.")?
            .apply(order)?;
        self.project_game();
        self.save_game();
        Ok(())
    }

    pub(super) fn play_action(&mut self, action: &str) {
        let result = self.execute_play_action(action);
        match result {
            Ok(()) => {
                self.close();
                self.render();
                if action == "play-assault" && self.game.as_ref().unwrap().assault.pending.is_some()
                {
                    self.open("play-retreat");
                }
            }
            Err(error) => {
                if let Some(alert) = document().get_element_by_id("play-error") {
                    alert.set_text_content(Some(error));
                } else {
                    self.message = error.into();
                    self.render();
                }
            }
        }
    }

    fn execute_play_action(&mut self, action: &str) -> Result<(), &'static str> {
        if matches!(action, "play-start" | "play-graziani" | "play-italy") {
            let scenario = match action {
                "play-graziani" => Some(Scenario::Graziani),
                "play-italy" => Some(Scenario::ItalianCampaign),
                _ => None,
            };
            let initial;
            let counters = if scenario.is_some() {
                initial = deployment::INITIAL
                    .iter()
                    .enumerate()
                    .map(|(i, &(identity, hex))| Counter {
                        id: i + 1,
                        identity: identity.into(),
                        hex: hex.parse().ok(),
                    })
                    .collect::<Vec<_>>();
                &initial
            } else {
                &self.counters
            };
            let pieces = counters
                .iter()
                .map(|c| {
                    Ok(Piece {
                        id: c.id,
                        identity: c.identity.clone(),
                        side: identity_side(
                            &self
                                .inventory
                                .find(&c.identity)
                                .ok_or("Unknown deployment identity.")?
                                .side,
                        )?,
                        hex: c.hex.ok_or("Place every counter before starting.")?,
                        supplies: None,
                        eliminated: false,
                        dug_in: false,
                    })
                })
                .collect::<Result<Vec<_>, &'static str>>()?;
            let selected_mode = selection("play-mode");
            return self.install_game(Game::new(Setup {
                name: scenario.map_or_else(|| input("play-name"), |s| s.title().into()),
                scenario,
                mode: Some(
                    MODES
                        .iter()
                        .find(|(_, label)| *label == selected_mode)
                        .ok_or("Choose a rules mode.")?
                        .0,
                ),
                calendar: if scenario.is_some() {
                    Calendar::new(1, 1)?
                } else {
                    Calendar::new(self.turn as u16, self.stage as u8)?
                },
                first: first(),
                pieces,
                seed: input("play-seed")
                    .parse()
                    .map_err(|_| "Dice seed must be a whole number from 0 to 4294967295.")?,
            })?);
        }
        if action == "play-import" {
            return self.install_game(Game::load(&text("play-save"))?);
        }
        let order = match action {
            "play-march" => Order::March {
                route: orders::route(self)?,
                note: "Confirmed terrain and segment conditions.".into(),
            },
            "play-barrage" => Order::Barrage {
                salvo: orders::salvo(self)?,
                note: "Single salvo resolved.".into(),
            },
            "play-armor" => orders::armor(self)?,
            "play-assault" => assault::order()?,
            "play-retreat" => {
                let defenders = self
                    .game
                    .as_ref()
                    .unwrap()
                    .assault
                    .pending
                    .as_ref()
                    .unwrap()
                    .defenders
                    .clone();
                self.issue(assault::withdraw()?)?;
                self.selected = defenders
                    .iter()
                    .find(|u| self.play_piece(u.id).is_some_and(|p| !p.eliminated))
                    .map(|u| u.id)
                    .or(Some(defenders[0].id));
                return Ok(());
            }
            "play-end-combat" => Order::EndCombat {},
            "play-roll" => Order::Roll {},
            "play-concede" => Order::Concede {},
            "play-delta" | "play-cutoff" | "play-score" | "play-objectives" => Order::Campaign {
                claim: victory::claim(action, self.game.as_ref().unwrap())?,
                note: text("play-note"),
            },
            "play-end" => Order::EndTurn {
                note: text("play-note"),
            },
            "play-stage" => Order::BeginStage {
                first: first(),
                note: text("play-note"),
            },
            other => {
                let id = self.selected.ok_or("Select a counter first.")?;
                let note = text("play-note");
                match other {
                    "play-move" => Order::Move {
                        id,
                        to: input("play-destination")
                            .trim()
                            .parse()
                            .map_err(|_| "Use a section hex, such as C4020.")?,
                        movement: movement()?,
                        fuel: if input("play-fuel-cost").trim().is_empty() {
                            None
                        } else {
                            Some(FuelPoints(points(&input("play-fuel-cost"))?))
                        },
                        note,
                    },
                    "play-combat" => Order::Combat {
                        attacker: id,
                        allocation: combat::allocation()?,
                        defender: selection("play-target")
                            .parse()
                            .map_err(|_| "Choose an enemy counter.")?,
                        attacker_lost: document()
                            .get_element_by_id("play-attacker-lost")
                            .unwrap()
                            .unchecked_into::<HtmlInputElement>()
                            .checked(),
                        defender_lost: document()
                            .get_element_by_id("play-defender-lost")
                            .unwrap()
                            .unchecked_into::<HtmlInputElement>()
                            .checked(),
                        note,
                    },
                    "play-supplies" => Order::Supplies {
                        id,
                        supplies: Supplies {
                            fuel: FuelPoints(points(&input("play-fuel"))?),
                            ammunition: AmmunitionPoints(points(&input("play-ammo"))?),
                            stores: StoresPoints(points(&input("play-stores"))?),
                            water: WaterPoints(points(&input("play-water"))?),
                        },
                        note,
                    },
                    "play-digin" => Order::DigIn {
                        id,
                        note,
                        delta: document()
                            .get_element_by_id("play-nile")
                            .is_some_and(|e| e.unchecked_into::<HtmlInputElement>().checked()),
                    },
                    _ => return Err("Unknown order."),
                }
            }
        };
        self.issue(order)
    }
}

fn identity_side(side: &str) -> Result<Side, &'static str> {
    match side {
        "axis" => Ok(Side::Axis),
        "allied" => Ok(Side::Commonwealth),
        _ => Err("Only Axis and Commonwealth identities can enter this game."),
    }
}

pub(super) fn detail(game: &Game, piece: &Piece) -> String {
    let mut effects = String::new();
    if let Some(toe) = game.barrage.remaining(piece.id) {
        effects.push_str(&format!(" · {toe} TOE left"));
    }
    if !piece.eliminated && game.barrage.pinned(piece.id) {
        effects.push_str(" · Pinned");
    }
    if game.assault.engaged(piece.id) {
        effects.push_str(" · Engaged");
    }
    if let Some(cp) = game.assault.retreat_cp(piece.id) {
        effects.push_str(&format!(" · {} CP retreated", quantity(cp)));
    }
    let spent = game.march.spent(piece.id);
    if spent.numerator != 0 {
        effects.push_str(&format!(" · {} CP marched", quantity(spent)));
    }
    let segment = if game.in_combat && !game.finished() {
        r#"<button data-action="play-end-combat">End combat segment</button>"#
    } else {
        ""
    };
    let supplies = piece
        .supplies
        .map(|s| {
            format!(
                "Fuel {} · Ammunition {} · Stores {} · Water {}",
                quantity(s.fuel.0),
                quantity(s.ammunition.0),
                quantity(s.stores.0),
                quantity(s.water.0)
            )
        })
        .unwrap_or("Supplies not recorded — tracked off-board until entered".into());
    format!(
        "<p class=\"play-summary\">{} · {}{}{effects}</p>{segment}<p>{supplies}</p>",
        side_name(piece.side),
        if piece.eliminated {
            "Eliminated"
        } else {
            "In play"
        },
        if piece.dug_in {
            " · Construction recorded"
        } else {
            ""
        }
    )
}

fn dump_report(game: &Game) -> String {
    if game.dumps.is_empty() {
        return String::new();
    }
    let rows: String = game
        .dumps
        .iter()
        .map(|d| {
            format!(
                "<li>{} · {} {} · {} fuel</li>",
                side_name(d.side),
                d.name,
                d.hex,
                quantity(d.fuel.0)
            )
        })
        .collect();
    format!("<details><summary>Fixed fuel dumps</summary><p>Use Move in a friendly dump hex to spend its fuel. Weekly and hot-weather losses are automatic here. Track captures, other supplies and mobile stocks separately.</p><ul>{rows}</ul></details>")
}

pub(super) fn dialog(b: &Board, name: &str) -> (&'static str, String) {
    let body = if name == "play" {
        if let Some(game) = &b.game {
            let log: String = game
                .log
                .iter()
                .rev()
                .take(100)
                .map(|line| format!("<li>{}</li>", escape(line)))
                .collect();
            let controls = if game.finished() {
                "<p>Game ended. Export the record below, or use New operation to clear it.</p>"
            } else if game.assault.pending.is_some() {
                r#"<button class="primary" data-action="retreat">Resolve retreat</button>"#
            } else if game.ready_to_score() {
                ""
            } else if game.awaiting_stage {
                r#"<div class="dialog-actions"><button data-action="end">Begin next stage</button><button data-action="concede">Concede game</button></div>"#
            } else if game.in_combat {
                r#"<div class="dialog-actions"><button data-action="play-end-combat">End combat segment</button><button data-action="play-roll">Roll D6</button><button data-action="end">Complete player portion</button><button data-action="concede">Concede game</button></div>"#
            } else {
                r#"<div class="dialog-actions"><button data-action="play-roll">Roll D6</button><button data-action="end">Complete player portion</button><button data-action="concede">Concede game</button></div>"#
            };
            format!(
                r#"<h2>{}</h2><p class="play-summary">{}</p>{}<p>{LIMITS}</p>{controls}<details><summary>Save / replace this game</summary><p>Autosaved in this browser after each accepted order. Copy this JSON to back it up; importing replaces the current game only after validation. Saves contain both players’ open information and notes.</p><label>Session JSON<textarea id="play-save" spellcheck="false">{}</textarea></label>{}</details><h3>Order log (latest 100)</h3><ol class="play-log">{log}</ol>"#,
                escape(game.name()),
                format_args!(
                    "{} · {}",
                    status(game),
                    MODES
                        .iter()
                        .find(|(mode, _)| Some(*mode) == game.mode())
                        .map_or("Legacy save: mode unspecified", |(_, label)| *label)
                ),
                format_args!("{}{}", victory::summary(game), dump_report(game)),
                escape(&game.save()),
                submit("play-import", "Replace with imported game")
            )
        } else {
            let (instructions, controls) = if b.counters.is_empty() {
                (format!("<p>September III, 1940 · Italy chooses who acts first. Start with {} fixed ground counters, weekly initiative rolls and regional weather.</p><details><summary>Partial deployment · §60</summary><p>{}</p></details>", deployment::INITIAL.len(), escape(deployment::NOTES)),
                r#"<p id="play-error" role="alert"></p><div class="combat-grid scenario-start"><button data-action="play-graziani"><strong>Graziani’s Offensive</strong><small>6 weeks · 18 stages · Hold objectives</small></button><button data-action="play-italy"><strong>The Italian Campaign</strong><small>20 weeks · 60 stages · Score territory</small></button></div><p>For a custom campaign, close this window and place both sides using Reinforcements.</p>"#.into())
            } else {
                (format!("<p>Use the counters you placed and the starting date from Campaign calendar. Supplies start unknown. Clear the board with New operation to choose an Italian scenario.</p>{}", field("play-name", "Operation / setup reference", "")), submit("play-start", "Start hot-seat game"))
            };
            format!(
                r#"<h2>Play on this board</h2>{instructions}<div class="score-grid">{}<label>Rules mode (fixed at setup)<select id="play-mode">{}</select></label>{}</div>{controls}<p>{LIMITS}</p><details><summary>Import a saved game</summary><label>Session JSON<textarea id="play-save" spellcheck="false"></textarea></label><button data-action="play-import">Import game</button></details>"#,
                first_field(),
                MODES
                    .iter()
                    .map(|(_, label)| format!("<option>{label}</option>"))
                    .collect::<String>(),
                field("play-seed", "Dice seed", "2026")
            )
        }
    } else if name == "play-assault" {
        assault::panel(b)
    } else if name == "play-retreat" {
        assault::retreat_panel(b.game.as_ref().unwrap())
    } else if matches!(name, "play-march" | "play-barrage" | "play-armor") {
        orders::panel(b, name)
    } else if name == "play-victory" {
        victory::panel(b.game.as_ref().unwrap())
    } else if name == "play-end" {
        let game = b.game.as_ref().unwrap();
        if game.awaiting_stage && game.scenario().is_some() {
            format!("<h2>Begin next operations stage</h2><p>{} holds initiative and chooses who acts first. Confirm preliminary orders below. Weather rolls when the stage begins.</p>{}{}{}", side_name(game.initiative.unwrap()), first_field(), note_field(), submit("play-stage", "Begin next stage"))
        } else if game.awaiting_stage {
            format!("<h2>Begin next operations stage</h2><p>Both player portions are complete. Resolve all applicable phases in the rulebook, including weekly initiative/convoys when the week changes and stage initiative declaration/weather. This button does not execute them.</p>{}{}{}", first_field(), note_field(), submit("play-stage", "Begin next stage"))
        } else {
            format!("<h2>Complete player portion</h2><p>Confirm movement, combat, reactions, convoy/rail movement, repair, patrol and all other applicable phases are adjudicated. The other player acts next; only after both portions can the stage advance.</p>{}{}", note_field(), submit("play-end", "Confirm player portion complete"))
        }
    } else if name == "play-concede" {
        format!("<h2>Concede this game?</h2><p>The active player concedes and the other side wins. No more orders can be issued; the saved game and log remain available.</p>{}", submit("play-concede", "Confirm concession"))
    } else {
        let piece = b.selected.and_then(|id| b.play_piece(id)).unwrap();
        let fields = match name {
            "play-move" => {
                let calculation = if b.game.as_ref().unwrap().detailed_logistics() {
                    let dump = b.game.as_ref().unwrap().local_dump(piece.hex).map(|d| format!(r#"<label><input type="checkbox" id="drive-dump">Draw from {} dump instead of unit ledger ({} fuel available)</label>"#, d.name, quantity(d.fuel.0))).unwrap_or_default();
                    format!(
                        r#"<h3>Motorized movement · §49.13</h3><p>Enter one complete segment. Each started group of five CP costs the full rate per TOE. Use these fields or a manual cost, never both.</p>{dump}<div class="score-grid">{}{}{}</div><output id="drive-preview" class="play-summary"></output>"#,
                        field("drive-cp", "Movement CP", ""),
                        field("drive-toe", "Moving TOE", ""),
                        field("drive-rate", "Fuel rate per TOE", "")
                    )
                } else {
                    String::new()
                };
                format!("<h2>Move counter {}</h2><p>Resolve route legality, terrain, reactions and breakdowns first. Record accessible fuel in the supply ledger before spending it. Leave all fuel fields blank for off-board tracking.</p><div class=\"combat-grid\">{}{}</div>{calculation}", piece.id, field("play-destination", "Destination hex", &piece.hex.to_string()), field("play-fuel-cost", "Adjudicated fuel cost (optional)", ""))
            }
            "play-combat" => {
                let options: String = b
                    .game
                    .as_ref()
                    .unwrap()
                    .pieces
                    .iter()
                    .filter(|p| p.side != piece.side && !p.eliminated)
                    .map(|p| {
                        format!(
                            "<option value=\"{}\">{} · {} · counter {}</option>",
                            p.id,
                            escape(&b.inventory.find(&p.identity).unwrap().name),
                            p.hex,
                            p.id
                        )
                    })
                    .collect();
                combat::panel(&options)
            }
            "play-supplies" => {
                let s = piece.supplies;
                format!("<h2>Record supply ledger</h2><p>Enter the new absolute balances after resolving access, transfers and expenditure. This is an adjudicated ledger, not free resupply. Fractions such as 3/2 are exact.</p>{}{}{}{}", field("play-fuel", "Fuel points", &s.map(|v| quantity(v.fuel.0)).unwrap_or_default()), field("play-ammo", "Ammunition points", &s.map(|v| quantity(v.ammunition.0)).unwrap_or_default()), field("play-stores", "Stores points", &s.map(|v| quantity(v.stores.0)).unwrap_or_default()), field("play-water", "Water points", &s.map(|v| quantity(v.water.0)).unwrap_or_default()))
            }
            _ => {
                let exception = if b
                    .game
                    .as_ref()
                    .unwrap()
                    .weather
                    .as_ref()
                    .is_some_and(|w| w.delta_exception(piece.hex.section()))
                {
                    r#"<label><input type="checkbox" id="play-nile">Both players confirm this hex is in the Nile Delta (§29.41)</label>"#
                } else {
                    ""
                };
                format!("<h2>Record construction</h2><p>Confirm the rulebook requirements, expenditure and completion. This marker does not automatically grant fortification or combat benefits.</p>{exception}")
            }
        };
        format!("{fields}{}{}", note_field(), submit(name, "Record order"))
    };
    let solo = if name == "play" {
        r#"<a href="?solo" target="_blank" rel="noopener">Play Road to Tobruk solo ↗</a> · Separate game in a new tab"#
    } else {
        ""
    };
    (
        "Rulebook hot-seat",
        format!("<div class=\"play-panel\">{solo}{body}</div>"),
    )
}
