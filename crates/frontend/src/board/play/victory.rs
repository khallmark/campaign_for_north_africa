use super::{
    document, field, input, note_field, selection, side_name, submit, Game, HtmlInputElement,
    JsCast, Scenario, Side,
};
use cna_sim::tabletop::campaign::{Claim, Scorecard, OBJECTIVES};

pub(super) fn summary(game: &Game) -> String {
    if let Some(result) = &game.result {
        format!("<p>{}</p>", result.detail)
    } else if let Some(s) = game.scenario().filter(|_| !game.finished()) {
        let weather = game.weather.as_ref().unwrap().summary();
        let fleet = if game.calendar.game_turn() == 1 {
            "Fire only. Movement starts in week 2."
        } else {
            "Movement and fire available."
        };
        let action = if game.ready_to_score() {
            r#"<button class="primary" data-action="victory">Score objectives</button>"#.to_owned()
        } else {
            format!(
                "{} chooses the order for {}.",
                side_name(game.initiative.unwrap()),
                if game.awaiting_stage {
                    "the next stage"
                } else {
                    "this stage"
                }
            )
        };
        let objectives = match s {
            Scenario::Graziani => "Italy: hold Alexandria or Cairo for strategic victory, Mersa Matruh and Siwa for decisive, or Sidi Barrani, Sollum, Fort Maddalena and Giarabub for tactical. Commonwealth: hold Tobruk for strategic, Bardia, Fort Maddalena, Sidi Omar, Sollum and Siwa for decisive, or Sollum, Halfaya Pass and Siwa for tactical.",
            Scenario::ItalianCampaign => "Score supplied territory. The higher total wins. If no Italian combat unit can trace supply on the map, the Commonwealth wins a strategic victory.",
        };
        format!("<p>{weather}</p><p>{action}</p><details><summary>Objectives and starting forces · {} weeks</summary><p>{objectives}</p><p>{}</p><p>Commonwealth fleet at setup: 1 battleship, 3 cruisers, 7 destroyers. {fleet} Supply bases: Cairo and Alexandria (§60.44).</p><p>{}</p></details>", s.last_turn(), s.guidance(), crate::view::escape(super::deployment::NOTES))
    } else if game.ready_to_score() {
        r#"<button class="primary" data-action="victory">Score campaign</button>"#.into()
    } else if !game.finished() && (game.delta_eligible() || game.calendar.game_turn() >= 35) {
        r#"<button data-action="victory">Check campaign victory</button>"#.into()
    } else {
        String::new()
    }
}

pub(super) fn panel(game: &Game) -> String {
    if let Some(s) = game.scenario() {
        let mut html = format!(
            "<h2>{} · Final objectives</h2><p>{}</p><div class=\"score-grid\">",
            s.title(),
            s.guidance()
        );
        for (i, name) in s.objectives().iter().enumerate() {
            html.push_str(&format!(r#"<label>{name}<select id="occupation-{i}" aria-label="{name}"><option value="">Neither qualifies</option><option value="axis">Italy</option><option value="commonwealth">Commonwealth</option></select></label>"#));
        }
        html.push_str("</div>");
        if s == Scenario::ItalianCampaign {
            html.push_str(r#"<label><input type="checkbox" id="isolated">No Italian combat unit can trace supply on the map</label>"#);
        }
        html.push_str(note_field());
        html.push_str(&submit("play-objectives", "Record final result"));
        return html;
    }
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

pub(super) fn claim(action: &str, game: &Game) -> Result<Claim, &'static str> {
    let owner = |i: usize| match selection(&format!("occupation-{i}")).as_str() {
        "axis" => Some(Side::Axis),
        "commonwealth" => Some(Side::Commonwealth),
        _ => None,
    };
    if let Some(s) = game.scenario() {
        return Ok(Claim::Italy {
            occupation: (0..s.objectives().len()).map(owner).collect(),
            isolated: document()
                .get_element_by_id("isolated")
                .is_some_and(|e| e.unchecked_into::<HtmlInputElement>().checked()),
        });
    }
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
            card.occupation = std::array::from_fn(owner);
            Ok(Claim::Points(card))
        }
    }
}
