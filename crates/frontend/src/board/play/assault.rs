use super::{document, escape, field, input, selection, submit, Board, Game, Order, Piece};
use cna_map::hex::Direction;
use cna_sim::tabletop::{
    assault::{Arm, Defense, Unit},
    march::Surface,
};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

fn element(id: &str) -> Element {
    document().get_element_by_id(id).unwrap()
}

fn rows(b: &Board, lead: &Piece, attacking: bool) -> String {
    let game = b.game.as_ref().unwrap();
    let (side, rating) = if attacking {
        ("a", "Offensive rating")
    } else {
        ("d", "Defensive rating")
    };
    std::iter::once(lead).chain(game.pieces.iter().filter(|p| {
        !p.eliminated && p.side == lead.side && p.hex == lead.hex && p.id != lead.id
    })).map(|p| {
        let id = p.id;
        let key = if id == lead.id { format!("assault-{side}") } else { format!("assault-{side}-{id}") };
        let identity=b.inventory.find(&p.identity).unwrap();
        let name = escape(&identity.name);
        let kind=match identity.role_id.as_deref(){
            Some("italian-tank" | "crusader" | "panzer") => "tank",
            Some("infantry" | "machinegun") => "infantry",
            _ => "",
        };
        let kinds:String=[("","Confirm kind"),("infantry","Infantry"),("tank","Tank")].into_iter().map(|(value,label)|{
            let selected=if value==kind {"selected"}else{""};
            format!(r#"<option value="{value}" {selected}>{label}</option>"#)
        }).collect();
        let pin = if game.barrage.pinned(id) { " · Pinned" } else { "" };
        let title = if attacking && id != lead.id {
            format!(r#"<label><input id="{key}-include" type="checkbox">Include #{id} {name}{pin}</label>"#)
        } else {
            format!("<strong>#{id} {name}{pin}</strong>")
        };
        let toe = game.barrage.remaining(id).map(|n| format!(r#"value="{n}" readonly"#)).unwrap_or_default();
        format!(r#"<div class="assault-row" data-piece="{id}" id="{key}">{title}
        <div class="assault-fields">
        <label>Kind<select id="{key}-kind">{kinds}</select></label>
        <label>Current TOE<input id="{key}-toe" inputmode="numeric" {toe}></label>
        <label>{rating}<input id="{key}-rating" inputmode="numeric"></label>
        </div></div>"#)
    }).collect()
}

pub(super) fn panel(b: &Board) -> String {
    let game = b.game.as_ref().unwrap();
    let a = b.play_piece(b.selected.unwrap()).unwrap();
    let mut targets = std::collections::BTreeSet::new();
    let options: String = game
        .pieces
        .iter()
        .filter(|d| {
            !d.eliminated
                && d.side != a.side
                && Direction::ALL
                    .iter()
                    .any(|&dir| a.hex.neighbor(dir) == Some(d.hex))
                && targets.insert(d.hex)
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
        return "<h2>No adjacent defenders</h2><p>Select a counter next to an enemy hex.</p>"
            .into();
    }
    format!(
        r#"<h2>Close assault from {}</h2><p>Confirm eligibility, ammunition and unit types. Include attackers from this hex and all defenders in the target hex. Use Combat result for guns or other special units.</p>
    <h3>Attackers</h3><div class="assault-force" id="assault-attackers">{}</div>
    <label>Defending hex<select id="assault-target">{options}</select></label>
    <div class="assault-force" id="assault-defenders"></div>
    <div class="score-grid" id="assault-priority" hidden><label>Attacker losses<select id="assault-attackers-first"><option value="infantry">Infantry first</option><option value="tank">Tanks first</option></select></label><label>Defender losses<select id="assault-defenders-first"><option value="infantry">Infantry first</option><option value="tank">Tanks first</option></select></label></div>
    <div class="score-grid">{}<label>Defense<select id="assault-defense"><option value="fight">Fight</option><option value="none">Uncommitted · retreat 3</option><option value="surrender">Surrender</option></select></label></div>
    <p>Positive shifts favor the attacker. The game applies 2:1 superiority and pins. Choose surrender if out of ammunition or at cohesion −17 or worse.</p>
    <output class="play-summary" id="assault-preview"></output>{}"#,
        a.hex,
        rows(b, a, true),
        field("assault-shift", "Other column shifts", "0"),
        submit("play-assault", "Resolve assault")
    )
}

fn force(container: &str) -> Result<Vec<Unit>, &'static str> {
    let rows = element(container)
        .query_selector_all(".assault-row")
        .unwrap();
    let mut units = Vec::new();
    for i in 0..rows.length() {
        let row = rows.item(i).unwrap().unchecked_into::<Element>();
        if row
            .query_selector("input[type=checkbox]:not(:checked)")
            .unwrap()
            .is_some()
        {
            continue;
        }
        let prefix = row.id();
        let number = |key| {
            input(&format!("{prefix}-{key}"))
                .trim()
                .parse()
                .map_err(|_| "Enter whole TOE and ratings.")
        };
        units.push(Unit {
            id: row
                .get_attribute("data-piece")
                .unwrap()
                .parse()
                .map_err(|_| "Select a counter.")?,
            arm: match selection(&format!("{prefix}-kind")).as_str() {
                "tank" => Arm::Tank,
                "infantry" => Arm::Infantry,
                _ => {
                    return Err("Confirm each unit’s kind or use Combat result for special units.")
                }
            },
            toe: number("toe")?,
            rating: number("rating")?,
        });
    }
    let tanks_first = selection(&format!("{container}-first")) == "tank";
    units.sort_by_key(|u| (u.arm == Arm::Tank) != tanks_first);
    Ok(units)
}

pub(super) fn order() -> Result<Order, &'static str> {
    Ok(Order::CombinedAssault {
        attackers: force("assault-attackers")?,
        defenders: force("assault-defenders")?,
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
        r#"<h2>Retreat or stand · {}</h2><p>{}</p>
    <p>Move away from the attacker toward supply or a city. Check terrain, stacking and enemy control. Each skipped step adds 10% losses. Tanks incur motor movement costs. Track fuel manually.</p>
    <label>Path from {}<input id="withdraw-path" readonly placeholder="Stand in place"></label>
    <div class="route-steps" id="withdraw-options"></div><button data-action="withdraw-step" id="withdraw-undo">Undo step</button>
    <label>Retreat surface<select id="withdraw-surface"><option value="map">Automatic · map terrain</option><option value="clear">Manual · clear ground</option><option value="road">Manual · connected road</option><option value="track">Manual · track over clear ground</option></select></label>
    <label><input type="checkbox" id="withdraw-city">Confirm major city at final position · waive remaining steps</label>
    <output class="play-summary" id="withdraw-preview"></output>{}"#,
        p.defenders
            .iter()
            .map(|u| format!("#{}", u.id))
            .collect::<Vec<_>>()
            .join(", "),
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
        let target = selection("assault-target");
        if document()
            .get_element_by_id("assault-d")
            .and_then(|row| row.get_attribute("data-piece"))
            .as_deref()
            != Some(target.as_str())
        {
            let lead = b.play_piece(target.parse().unwrap()).unwrap();
            element("assault-defenders").set_inner_html(&rows(b, lead, false));
        }
        let multiple = element("assault-attackers").child_element_count() > 1
            || element("assault-defenders").child_element_count() > 1;
        element("assault-priority")
            .toggle_attribute_with_force("hidden", !multiple)
            .unwrap();
        element("play-error").set_text_content(None);
        let preview = order().and_then(|order| {
            let Order::CombinedAssault {
                attackers,
                defenders,
                shift,
                defense,
            } = order
            else {
                unreachable!()
            };
            let summary = game.assault_preview(&attackers, &defenders, shift)?;
            Ok(match defense {
                Defense::Fight => summary,
                Defense::Surrender => "All defenders surrender. No combat roll.".into(),
                Defense::Uncommitted => {
                    "All defenders retreat three hexes or take extra losses. No combat roll.".into()
                }
            })
        });
        element("assault-preview").set_text_content(Some(&preview.unwrap_or_else(str::to_owned)));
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
