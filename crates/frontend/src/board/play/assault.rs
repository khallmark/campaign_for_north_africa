use super::{document, escape, field, input, selection, submit, Board, Game, Order};
use cna_map::hex::Direction;
use cna_sim::tabletop::{
    assault::{Defense, Infantry},
    march::Surface,
};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

fn element(id: &str) -> Element {
    document().get_element_by_id(id).unwrap()
}

pub(super) fn panel(b: &Board) -> String {
    let game = b.game.as_ref().unwrap();
    let a = b.play_piece(b.selected.unwrap()).unwrap();
    let options: String = game
        .pieces
        .iter()
        .filter(|d| {
            !d.eliminated
                && d.side != a.side
                && Direction::ALL
                    .iter()
                    .any(|&dir| a.hex.neighbor(dir) == Some(d.hex))
                && !game
                    .pieces
                    .iter()
                    .any(|p| !p.eliminated && p.hex == d.hex && p.id != d.id)
        })
        .map(|d| {
            format!(
                r#"<option value="{}">{} · {} · #{}</option>"#,
                d.id,
                escape(&b.inventory.find(&d.identity).unwrap().name),
                d.hex,
                d.id
            )
        })
        .collect();
    if options.is_empty() {
        return "<h2>No lone adjacent defender</h2><p>Use Combat result for stacks and mixed forces.</p>".into();
    }
    format!(
        r#"<h2>Close assault from {}</h2><p>Commit one foot infantry counter per side. Confirm ammunition, eligibility and shifts. Use Combat result for mixed forces.</p>
    <label>Defender<select id="assault-target">{options}</select></label>
    <div class="score-grid">{}{}</div><div class="score-grid">{}{}</div>
    <div class="score-grid">{}<label>Defense<select id="assault-defense"><option value="fight">Fight</option><option value="none">Uncommitted · retreat 3</option><option value="surrender">Surrender</option></select></label></div>
    <p>Positive shifts favor the attacker. The game applies 2:1 superiority and pins. Choose surrender if out of ammunition or at cohesion −17 or worse.</p>{}"#,
        a.hex,
        field("assault-a-toe", "Attacker TOE", ""),
        field("assault-a-rating", "Offensive rating", ""),
        field("assault-d-toe", "Defender TOE", ""),
        field("assault-d-rating", "Defensive rating", ""),
        field("assault-shift", "Other column shifts", "0"),
        submit("play-assault", "Resolve assault")
    )
}

pub(super) fn order(b: &Board) -> Result<Order, &'static str> {
    let unit = |id, side| -> Result<Infantry, &'static str> {
        let number = |key| {
            input(&format!("assault-{side}-{key}"))
                .trim()
                .parse()
                .map_err(|_| "Enter whole TOE and ratings.")
        };
        Ok(Infantry {
            id,
            toe: number("toe")?,
            rating: number("rating")?,
        })
    };
    Ok(Order::Assault {
        attacker: unit(b.selected.unwrap(), "a")?,
        defender: unit(
            selection("assault-target")
                .parse()
                .map_err(|_| "Select a defender.")?,
            "d",
        )?,
        defense: match selection("assault-defense").as_str() {
            "none" => Defense::Uncommitted,
            "surrender" => Defense::Surrender,
            _ => Defense::Fight,
        },
        shift: input("assault-shift")
            .trim()
            .parse()
            .map_err(|_| "Enter signed whole column shifts.")?,
    })
}

pub(super) fn retreat_panel(game: &Game) -> String {
    let p = game.assault.pending.as_ref().unwrap();
    format!(
        r#"<h2>Retreat or stand · #{}</h2><p>{}</p>
    <p>Move away from the attacker toward supply or a city. Check terrain, stacking and enemy control. Each skipped step adds 10% losses.</p>
    <label>Path from {}<input id="withdraw-path" readonly placeholder="Stand in place"></label>
    <div class="route-steps" id="withdraw-options"></div><button data-action="withdraw-step" id="withdraw-undo">Undo step</button>
    <label>Retreat surface<select id="withdraw-surface"><option value="map">Automatic · map terrain</option><option value="clear">Manual · clear ground</option><option value="road">Manual · connected road</option><option value="track">Manual · track over clear ground</option></select></label>
    <label><input type="checkbox" id="withdraw-city">Confirm major city at final position · waive remaining steps</label>
    <output class="play-summary" id="withdraw-preview"></output>{}"#,
        p.defender.id,
        escape(game.log.last().unwrap()),
        p.origin,
        submit("play-retreat", "Confirm decision")
    )
}

pub(super) fn withdraw() -> Result<Order, &'static str> {
    Ok(Order::Retreat {
        path: input("withdraw-path")
            .split_whitespace()
            .map(|s| s.parse().map_err(|_| "Invalid retreat hex."))
            .collect::<Result<_, _>>()?,
        surface: match selection("withdraw-surface").as_str() {
            "road" => Surface::Road,
            "track" => Surface::Track,
            "clear" => Surface::Clear,
            _ => Surface::Map,
        },
        major_city: element("withdraw-city")
            .unchecked_into::<HtmlInputElement>()
            .checked(),
    })
}

pub(in crate::board) fn step(b: &Board, control: &Element) {
    let path = element("withdraw-path").unchecked_into::<HtmlInputElement>();
    let mut entries: Vec<_> = path.value().split_whitespace().map(str::to_owned).collect();
    if let Some(hex) = control.get_attribute("data-hex") {
        entries.push(hex);
    } else {
        entries.pop();
    }
    path.set_value(&entries.join(" "));
    element("withdraw-city")
        .unchecked_into::<HtmlInputElement>()
        .set_checked(false);
    refresh(b);
}

pub(in crate::board) fn refresh(b: &Board) {
    let game = b.game.as_ref().unwrap();
    if document().get_element_by_id("assault-target").is_some() {
        for (side, id) in [
            ("a", b.selected.unwrap()),
            ("d", selection("assault-target").parse().unwrap()),
        ] {
            let toe = element(&format!("assault-{side}-toe")).unchecked_into::<HtmlInputElement>();
            let remaining = game.barrage.remaining(id);
            if side == "d" || remaining.is_some() {
                toe.set_value(&remaining.map(|n| n.to_string()).unwrap_or_default());
            }
            toe.set_read_only(remaining.is_some());
        }
        element("assault-d-rating")
            .unchecked_into::<HtmlInputElement>()
            .set_value("");
    } else if let Ok(order) = withdraw() {
        let Order::Retreat { ref path, .. } = order else {
            return;
        };
        element("play-error").set_text_content(None);
        let options: String = game
            .retreat_choices(path)
            .iter()
            .map(|h| format!(r#"<button data-action="withdraw-step" data-hex="{h}">{h}</button>"#))
            .collect();
        element("withdraw-options").set_inner_html(&options);
        element("withdraw-undo")
            .toggle_attribute_with_force("disabled", path.is_empty())
            .unwrap();
        let mut preview = game.clone();
        let text = match preview.apply(order) {
            Ok(()) => preview.log.last().unwrap().as_str(),
            Err(reason) => reason,
        };
        element("withdraw-preview").set_text_content(Some(text));
    }
}
