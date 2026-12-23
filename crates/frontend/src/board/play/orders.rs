use super::{
    combat, document, escape, field, input, points, quantity, selection, submit, Board, FuelPoints,
    Game, MovementFuel, Piece, ToePoints,
};
use cna_map::{
    geometry,
    hex::{Direction, HexId},
};
use cna_sim::{
    official::strength::{Allocation, Fire},
    tabletop::{
        armor::Force,
        barrage::{Salvo, Target},
        march::{Drive, Route, Surface},
        Order,
    },
};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

fn element(id: &str) -> Element {
    document().get_element_by_id(id).unwrap()
}

fn checked(id: &str) -> bool {
    document()
        .get_element_by_id(id)
        .is_some_and(|e| e.unchecked_into::<HtmlInputElement>().checked())
}

fn choices(game: &Game, hex: HexId) -> String {
    Direction::ALL.into_iter().zip(["→", "↘", "↙", "←", "↖", "↗"]).filter_map(|(direction, arrow)| {
        let next = hex.neighbor(direction).filter(|h| geometry::contains_hex(*h))?;
        let disabled = if game.pieces.iter().any(|p| !p.eliminated && p.side != game.active && p.hex == next) { "disabled" } else { "" };
        Some(format!(r#"<button data-action="route-step" data-hex="{next}" {disabled}>{arrow} {next}</button>"#))
    }).collect()
}

pub(in crate::board) fn step(b: &Board, control: &Element) {
    let path = element("route-path").unchecked_into::<HtmlInputElement>();
    let mut steps: Vec<_> = path.value().split_whitespace().map(str::to_owned).collect();
    if let Some(hex) = control.get_attribute("data-hex") {
        steps.push(hex);
    } else {
        steps.pop();
    }
    path.set_value(&steps.join(" "));
    preview(b);
}

pub(super) fn route(b: &Board) -> Result<Route, &'static str> {
    let cpa = input("route-cpa")
        .trim()
        .parse()
        .map_err(|_| "Enter the printed CPA.")?;
    let fuel = if cpa > 10 && b.game.as_ref().unwrap().detailed_logistics() {
        Some(Drive {
            toe: ToePoints(points(&input("route-toe"))?),
            rate: FuelPoints(points(&input("route-rate"))?),
            from_dump: checked("route-dump"),
        })
    } else {
        None
    };
    Ok(Route {
        id: b.selected.unwrap(),
        path: input("route-path")
            .split_whitespace()
            .map(|v| {
                v.parse()
                    .map_err(|_| "Use spaces between hexes, for example C4021 C4022.")
            })
            .collect::<Result<_, _>>()?,
        surface: match selection("route-surface").as_str() {
            "map" => Surface::Map,
            "road" => Surface::Road,
            "track" => Surface::Track,
            "clear" => Surface::Clear,
            _ => return Err("Select a route surface."),
        },
        cpa,
        cohesion: input("route-cohesion")
            .trim()
            .parse()
            .map_err(|_| "Enter a whole cohesion level.")?,
        fuel,
    })
}

fn allocation() -> Result<Allocation, &'static str> {
    Ok(Allocation {
        fire: Fire::Barrage,
        attack: combat::terms("salvo-attack")?,
        defense: vec![],
    })
}

pub(super) fn salvo(b: &Board) -> Result<Salvo, &'static str> {
    Ok(Salvo {
        attacker: b.selected.unwrap(),
        defender: selection("salvo-target")
            .parse()
            .map_err(|_| "Choose an adjacent target.")?,
        target: match selection("salvo-class").as_str() {
            "armor" => Target::Armor,
            "gun" => Target::Gun,
            _ => Target::Infantry,
        },
        allocation: allocation()?,
        toe: input("salvo-toe")
            .trim()
            .parse()
            .map_err(|_| "Enter target strength in whole TOE points.")?,
        shift: input("salvo-shift")
            .trim()
            .parse()
            .map_err(|_| "Enter the best defensive shift as a nonnegative number.")?,
        trucks: input("salvo-trucks")
            .trim()
            .parse()
            .map_err(|_| "Enter the number of exposed trucks.")?,
        mounted: checked("salvo-mounted"),
    })
}

pub(super) fn armor(b: &Board) -> Result<Order, &'static str> {
    let force = |id, side: &str| -> Result<Force, &'static str> {
        let number = |key: &str| {
            input(&format!("armor-{side}-{key}"))
                .trim()
                .parse()
                .map_err(|_| "Enter whole numbers for both armor units.")
        };
        Ok(Force {
            id,
            toe: number("toe")?,
            protection: number("protection")?,
            rating: number("rating")?,
        })
    };
    Ok(Order::AntiArmor {
        attacker: force(b.selected.unwrap(), "a")?,
        defender: force(
            selection("armor-target")
                .parse()
                .map_err(|_| "Choose a defender.")?,
            "d",
        )?,
        shift: input("armor-shift")
            .trim()
            .parse()
            .map_err(|_| "Enter a nonnegative defensive shift.")?,
    })
}

pub(in crate::board) fn preview(b: &Board) {
    let game = b.game.as_ref().unwrap();
    element("play-error").set_text_content(None);
    if b.modal == Some("play-armor") {
        let id = selection("armor-target").parse().unwrap();
        let toe = element("armor-d-toe").unchecked_into::<HtmlInputElement>();
        toe.set_value(
            &game
                .barrage
                .remaining(id)
                .map(|n| n.to_string())
                .unwrap_or_default(),
        );
        for field in ["armor-d-rating", "armor-d-protection"] {
            element(field)
                .unchecked_into::<HtmlInputElement>()
                .set_value("");
        }
        return;
    }
    let result = if b.modal == Some("play-march") {
        let origin = b.play_piece(b.selected.unwrap()).unwrap().hex;
        let path = input("route-path");
        let cpa = input("route-cpa").trim().parse::<u16>().unwrap_or_default();
        let mut last = origin;
        let mut observations = Vec::new();
        for hex in path.split_whitespace() {
            let Ok(next) = hex.parse() else { break };
            observations.push(game.map_step_summary(last, next, cpa));
            last = next;
        }
        let heading = if selection("route-surface") == "map" {
            "Automatic · provisional map"
        } else {
            "Manual costs selected · provisional map for comparison"
        };
        element("route-observations")
            .set_text_content(Some(&format!("{heading}\n{}", observations.join("\n"))));
        element("route-choices").set_inner_html(&choices(game, last));
        if game.detailed_logistics() {
            element("route-motor")
                .toggle_attribute_with_force("hidden", cpa <= 10)
                .unwrap();
        }
        route(b).and_then(|r| {
            let cp = game.march_cost(&r)?;
            let mut label = format!(
                "{} hex{} · {} CP",
                r.path.len(),
                if r.path.len() == 1 { "" } else { "es" },
                quantity(cp)
            );
            if let Some(d) = r.fuel {
                let cost = MovementFuel {
                    cp,
                    toe: d.toe,
                    rate: d.rate,
                    from_dump: d.from_dump,
                }
                .cost()?;
                label.push_str(&format!(" · {} fuel", quantity(cost.0)));
            }
            Ok(label)
        })
    } else {
        let id = selection("salvo-target").parse().unwrap();
        let toe = element("salvo-toe").unchecked_into::<HtmlInputElement>();
        if let Some(n) = game.barrage.remaining(id) {
            toe.set_value(&n.to_string());
            toe.set_read_only(true);
        } else if toe.read_only() {
            toe.set_value("");
            toe.set_read_only(false);
        }
        allocation().and_then(|a| a.summary())
    };
    element("order-preview").set_text_content(Some(&result.unwrap_or_else(str::to_owned)));
}

fn march_panel(game: &Game, piece: &Piece) -> String {
    if game.in_combat {
        return r#"<h2>Combat in progress</h2><p>Finish all attacks first. Ending combat removes artillery pins.</p><div class="dialog-actions"><button data-action="play-end-combat">End combat segment</button></div>"#.into();
    }
    let fuel = if game.detailed_logistics() {
        let dump = game.local_dump(piece.hex).map(|d| format!(r#"<label><input id="route-dump" type="checkbox">Use {} dump · {} fuel</label>"#, d.name, quantity(d.fuel.0))).unwrap_or_default();
        format!(
            r#"<div id="route-motor" hidden><div class="score-grid">{}{}</div>{dump}</div>"#,
            field("route-toe", "Moving TOE", ""),
            field("route-rate", "Fuel rate per TOE", "")
        )
    } else {
        String::new()
    };
    format!(
        r#"<h2>Plot route from {}</h2><p>Choose adjacent hexes or type a path. Select Automatic for per-step map costs, or confirm one manual surface throughout. Verify crossings, vehicle eligibility, control zones, weather and breakdowns. Use Move for special costs.</p>
    <div class="score-grid"><label>Route surface<select id="route-surface"><option value="map">Automatic · map terrain</option><option value="clear">Manual · clear ground</option><option value="road">Manual · connected road</option><option value="track">Manual · track over clear ground</option></select></label>{}{}</div>{fuel}
    <label>Route after departure<input id="route-path" placeholder="Choose adjacent hexes below" maxlength="3000"></label>
    <div class="route-steps" id="route-choices">{}</div><button data-action="route-step">Undo step</button>
    <p id="route-observations" style="white-space:pre-line;max-height:9em;overflow:auto"></p>
    <output class="play-summary" id="order-preview">{} CP marched this portion</output>{}"#,
        piece.hex,
        field("route-cpa", "Printed CPA", ""),
        field("route-cohesion", "Cohesion level", "0"),
        choices(game, piece.hex),
        quantity(game.march.spent(piece.id)),
        submit("play-march", "March")
    )
}

pub(super) fn panel(b: &Board, name: &str) -> String {
    let game = b.game.as_ref().unwrap();
    let piece = b.play_piece(b.selected.unwrap()).unwrap();
    if name == "play-march" {
        return march_panel(game, piece);
    }
    let mut targets = game
        .pieces
        .iter()
        .filter(|p| {
            !p.eliminated
                && p.side != piece.side
                && Direction::ALL
                    .iter()
                    .any(|&d| piece.hex.neighbor(d) == Some(p.hex))
        })
        .peekable();
    let Some(first) = targets.peek() else {
        return format!("<h2>No adjacent enemy</h2><p>Counter {} at {} needs an enemy in a neighboring hex for this attack.</p>", piece.id, piece.hex);
    };
    let remaining = game.barrage.remaining(first.id);
    let options: String = targets
        .map(|p| {
            format!(
                "<option value=\"{}\">{} · {} · #{}</option>",
                p.id,
                escape(&b.inventory.find(&p.identity).unwrap().name),
                p.hex,
                p.id
            )
        })
        .collect();
    if name == "play-armor" {
        let fields = |side: &str, toe: Option<u16>| {
            format!(
                r#"<div class="score-grid">{}{}{}</div>"#,
                field(
                    &format!("armor-{side}-toe"),
                    "Current TOE",
                    &toe.map(|n| n.to_string()).unwrap_or_default()
                ),
                field(&format!("armor-{side}-rating"), "Anti-armor rating", ""),
                field(&format!("armor-{side}-protection"), "Armor protection", "")
            )
        };
        return format!(
            r#"<h2>Anti-armor fire · {}</h2><p>Use one fully committed tank unit per side. Confirm eligibility, ammunition and crossings first. Enter 0 rating for no fire. Both sides fire before losses. Track wrecks separately.</p>
        <h3>Attacker · #{}</h3>{}<div class="combat-grid"><label>Defender<select id="armor-target">{options}</select></label>{}</div>{}
        <p>For mixed forces or halftracks use Combat result.</p>{}"#,
            piece.hex,
            piece.id,
            fields("a", game.barrage.remaining(piece.id)),
            field("armor-shift", "Defensive column shift", "0"),
            fields("d", remaining),
            submit("play-armor", "Resolve both sides")
        );
    }
    format!(
        r#"<h2>Artillery barrage · {}</h2><p>Resolve a single salvo against an adjacent unit. Confirm artillery eligibility, ammunition and any simultaneous fire first. Losses apply immediately.</p>
    <div class="combat-grid"><label>Adjacent target<select id="salvo-target">{options}</select></label><label>Target class<select id="salvo-class"><option value="infantry">Infantry</option><option value="armor">Armor</option><option value="gun">Gun</option></select></label></div>
    <div class="score-grid"><label>Current target TOE<input id="salvo-toe" value="{}" {}></label>{}{}</div>
    <label><input type="checkbox" id="salvo-mounted">Infantry riding in trucks</label>
    <label>Barrage rating × firing TOE<input id="salvo-attack" maxlength="1000" placeholder="9×3 + 18×3 + 9×3"></label>
    <output class="play-summary" id="order-preview">Two dice per roll · §12.6</output>{}"#,
        piece.hex,
        remaining.map(|n| n.to_string()).unwrap_or_default(),
        if remaining.is_some() { "readonly" } else { "" },
        field("salvo-shift", "Best defensive shift", "0"),
        field("salvo-trucks", "Exposed truck points", "0"),
        submit("play-barrage", "Roll and apply barrage")
    )
}
