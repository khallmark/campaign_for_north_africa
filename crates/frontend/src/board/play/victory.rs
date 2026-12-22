use super::{document, field, input, note_field, Game, HtmlSelectElement, JsCast, Side};
use cna_sim::tabletop::campaign::{Claim, Scorecard, OBJECTIVES};

pub(super) fn summary(game: &Game) -> String {
    if let Some(result) = &game.result {
        format!("<p>{}</p>", result.detail)
    } else if game.ready_to_score() {
        r#"<button class="primary" data-action="victory">Score campaign</button>"#.into()
    } else if !game.finished() && (game.delta_eligible() || game.calendar.game_turn() >= 35) {
        r#"<button data-action="victory">Check campaign victory</button>"#.into()
    } else {
        String::new()
    }
}

pub(super) fn panel(game: &Game) -> String {
    let mut html = String::from("<h2>Campaign victory</h2><p>Section 64 · Both players must verify the conditions against the map and ledgers. Check the immediate victories first. Recording a result ends play.</p>");
    if game.delta_eligible() {
        html.push_str(r#"<details><summary>§64.71 · Axis holds the Delta</summary><p>Axis occupied every hex of Alexandria and Cairo for the whole turn. Every occupying unit traces to a dump supplied from Tobruk or Tripoli within 90 truck MP.</p><label>Longest qualifying route (truck MP)<input id="delta-route" inputmode="numeric"></label><button data-action="play-delta">Confirm Axis victory</button></details>"#);
    }
    if game.calendar.game_turn() >= 35 {
        html.push_str(r#"<details><summary>§64.72 · Axis supply cut off</summary><p>Check every Axis combat unit for a route within 60 truck MP to a dump supplied from Tobruk or Tripoli. Exclude aircraft and coastal shipping.</p><label>Shortest Axis route (truck MP, or “none” if no route exists)<input id="axis-route"></label><button data-action="play-cutoff">Confirm Commonwealth victory</button></details>"#);
    }
    html.push_str(note_field());
    html.push_str(r#"<p id="play-error" role="alert"></p>"#);
    if game.ready_to_score() {
        html.push_str(r#"<h3>Final occupation · §64.73</h3><p>Count only combat units with at least 1 TOE, a week of stores and water, and enough fuel and ammunition for three shots and 20 CP of movement.</p><div class="score-grid">"#);
        for (i, (name, a, c)) in OBJECTIVES.iter().enumerate() {
            html.push_str(&format!(r#"<label>{name}<select id="occupation-{i}" aria-label="{name}"><option value="">Unoccupied</option><option value="axis">Axis · {a} VP</option><option value="commonwealth">Commonwealth · {c} VP</option></select></label>"#));
        }
        html.push_str("</div><h3>Unused replacements · §64.74</h3><p>Exclude aircraft, trucks and Commonwealth infantry.</p><div class=\"score-grid\">");
        html.push_str(&field("axis-rp", "Axis replacement points", "0"));
        html.push_str(&field("cw-rp", "Commonwealth replacement points", "0"));
        html.push_str("</div><h3>Commonwealth voluntary withdrawals · §64.75</h3><p>Count eligible infantry, armour, artillery and anti-tank battalions at 75% TOE or more starting in Alexandria or Cairo. Exclude AA and mandatory withdrawals. Allow six months after return before another withdrawal. Each week earns ½ VP, capped at 3 per unit. Each return costs 2 VP.</p>");
        html.push_str(&field(
            "withdrawals",
            "Weeks absent per unit, separated by commas (e.g. 3, 7)",
            "",
        ));
        html.push_str(&field("returns", "Returning units", "0"));
        html.push_str(r#"<div class="dialog-actions"><button data-action="close">Cancel</button><button class="primary" data-action="play-score">Record final score</button></div>"#);
    }
    html
}

pub(super) fn claim(action: &str) -> Result<Claim, &'static str> {
    let number = |id| {
        input(id)
            .trim()
            .parse::<u32>()
            .map_err(|_| "Enter nonnegative whole numbers.")
    };
    match action {
        "play-delta" => Ok(Claim::Delta {
            longest_route: number("delta-route")?,
        }),
        "play-cutoff" => Ok(Claim::AxisCutOff {
            shortest_route: if input("axis-route").trim().eq_ignore_ascii_case("none") {
                None
            } else {
                Some(number("axis-route")?)
            },
        }),
        _ => {
            let mut card = Scorecard {
                axis_replacements: number("axis-rp")?,
                commonwealth_replacements: number("cw-rp")?,
                returns: number("returns")?,
                ..Default::default()
            };
            let weeks = input("withdrawals");
            if !weeks.trim().is_empty() {
                card.withdrawals = weeks
                    .split(',')
                    .map(|w| {
                        w.trim().parse().map_err(|_| {
                            "Enter one whole number of weeks per unit, separated by commas."
                        })
                    })
                    .collect::<Result<_, _>>()?;
            }
            for (i, owner) in card.occupation.iter_mut().enumerate() {
                let select: HtmlSelectElement = document()
                    .get_element_by_id(&format!("occupation-{i}"))
                    .unwrap()
                    .unchecked_into();
                *owner = match select.value().as_str() {
                    "axis" => Some(Side::Axis),
                    "commonwealth" => Some(Side::Commonwealth),
                    _ => None,
                };
            }
            Ok(Claim::Points(card))
        }
    }
}
