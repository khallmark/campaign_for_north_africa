//! The solo save is an order history, never an editable copy of unit stats.
use crate::{inventory::Inventory, App, Deployment};
use cna_sim::sandbox::*;
use serde::{Deserialize, Serialize};

const KEY: &str = "cna-tobruk-solo-v1";

#[derive(Serialize, Deserialize)]
pub(super) enum Order {
    Move(String, i32, i32),
    Attack(String, String),
    Support(String, String),
    DigIn(String),
    Resupply(String),
    Deploy(Deployment, i32, i32),
    End,
}

pub fn reserve_available(game: &State) -> bool {
    game.stage == 1
        && game.outcome.is_none()
        && !game
            .units
            .iter()
            .any(|u| u.id.starts_with("reinforcement-"))
}

pub fn entry_hex(h: Hex) -> bool {
    h.c >= COLS - 3
}

impl Order {
    fn execute(&self, game: &mut State, inventory: &Inventory) -> ActionResult {
        match self {
            Self::Move(id, c, r) => move_unit(game, id, Hex { c: *c, r: *r }),
            Self::Attack(id, target) => attack(game, id, target, "allied"),
            Self::Support(id, target) => support_unit(game, id, target),
            Self::DigIn(id) => dig_in(game, id),
            Self::Resupply(id) => resupply(game, id),
            Self::End => end_stage(game),
            Self::Deploy(d, c, r) => {
                let hex = Hex { c: *c, r: *r };
                let identity = d.identity_id.as_deref().and_then(|id| inventory.find(id));
                if !reserve_available(game)
                    || !entry_hex(hex)
                    || (d.identity_id.is_some()
                        && identity.and_then(|i| i.role_id.as_ref()) != Some(&d.role_id))
                {
                    return ActionResult {
                        ok: false,
                        message: "Choose one reserve on the eastern edge in stage one.".into(),
                    };
                }
                let result = deploy_unit(game, &d.role_id, &d.side, hex);
                if result.ok {
                    if let Some(identity) = identity {
                        let unit = game.units.last_mut().unwrap();
                        unit.identity_id = d.identity_id.clone();
                        unit.name = identity.name.clone();
                    }
                }
                result
            }
        }
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

impl App {
    pub(super) fn issue(&mut self, order: Order) -> bool {
        let result = order.execute(&mut self.game, &self.inventory);
        let accepted = result.ok;
        self.apply(result);
        if accepted {
            self.mode = "inspect";
            self.orders.push(order);
            self.save_solo();
        }
        accepted
    }

    pub(super) fn save_solo(&mut self) {
        let json = serde_json::to_string(&self.orders).unwrap();
        if !storage().is_some_and(|s| s.set_item(KEY, &json).is_ok()) {
            self.message
                .push_str(" Browser storage unavailable. Progress won't survive reload.");
            self.error = true;
        }
    }

    pub(super) fn resume_solo(&mut self) {
        let Some(json) = storage().and_then(|s| s.get_item(KEY).ok().flatten()) else {
            return;
        };
        let mut game = new_game();
        if let Ok(orders) = serde_json::from_str::<Vec<Order>>(&json) {
            if orders.is_empty() {
                return;
            }
            if orders
                .iter()
                .all(|order| order.execute(&mut game, &self.inventory).ok)
            {
                self.game = game;
                self.orders = orders;
                self.apply(ActionResult {
                    ok: true,
                    message: "Solo operation resumed. Secure Tobruk before the end of stage 12."
                        .into(),
                });
                return;
            }
        }
        self.message =
            "Could not replay the solo save. Your first order will start a fresh battle.".into();
        self.error = true;
    }
}
