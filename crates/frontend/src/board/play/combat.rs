use super::{document, input, selection};
use cna_sim::official::strength::{Allocation, Fire};

pub(super) fn panel(options: &str) -> String {
    format!(
        r#"<h2>Record combat result</h2>
    <div class="combat-grid">
      <label>Enemy counter<select id="play-target">{options}</select></label>
      <label>Combat strength (§11)<select id="strength-fire">
        <option value="manual">Calculate off-board</option><option value="barrage">Barrage</option>
        <option value="armor">Anti-armor</option><option value="assault">Close assault</option>
        <option value="probe">Probe</option><option value="aa">AA/Flak</option>
      </select></label>
    </div>
    <section id="strength-fields" hidden>
      Enter rating × TOE for each unit firing at this target. Separate units with +, even across hexes.
      <div class="combat-grid">
        <label>Attack rating × TOE<input id="strength-attack" placeholder="9×3 + 18×3 + 9×3" maxlength="1000"></label>
        <div id="strength-opponent" hidden><label>Defense rating × TOE<input id="strength-defense" placeholder="4×2" maxlength="1000"></label></div>
      </div>
      <output class="play-summary" id="strength-total"></output>
    </section>
    <p>Resolve range, fire, morale, retreat and costs with the rulebook. Note partial TOE losses below. Check only counters removed entirely.</p>
    <div class="combat-grid"><label><input type="checkbox" id="play-attacker-lost" />Attacker eliminated</label><label><input type="checkbox" id="play-defender-lost" />Defender eliminated</label></div>"#
    )
}

pub(super) fn terms(id: &str) -> Result<Vec<(u16, u16)>, &'static str> {
    let error = "Use whole rating × TOE pairs, such as 9×3 + 18×3.";
    input(id)
        .split('+')
        .map(|term| {
            let (rating, toe) = term.split_once(['×', 'x', 'X', '*']).ok_or(error)?;
            Ok((
                rating.trim().parse().map_err(|_| error)?,
                toe.trim().parse().map_err(|_| error)?,
            ))
        })
        .collect()
}

pub(super) fn allocation() -> Result<Option<Allocation>, &'static str> {
    let fire = match selection("strength-fire").as_str() {
        "manual" => return Ok(None),
        "barrage" => Fire::Barrage,
        "armor" => Fire::AntiArmor,
        "assault" => Fire::CloseAssault,
        "probe" => Fire::Probe,
        "aa" => Fire::Flak,
        _ => return Err("Choose a combat type."),
    };
    Ok(Some(Allocation {
        fire,
        attack: terms("strength-attack")?,
        defense: if matches!(fire, Fire::CloseAssault | Fire::Probe) {
            terms("strength-defense")?
        } else {
            vec![]
        },
    }))
}

pub(in crate::board) fn preview() {
    let fire = selection("strength-fire");
    let element = |id| document().get_element_by_id(id).unwrap();
    element("play-error").set_text_content(None);
    element("strength-fields")
        .toggle_attribute_with_force("hidden", fire == "manual")
        .unwrap();
    element("strength-opponent")
        .toggle_attribute_with_force("hidden", !matches!(fire.as_str(), "assault" | "probe"))
        .unwrap();
    let result = allocation().and_then(|a| a.map(|terms| terms.summary()).transpose());
    element("strength-total").set_text_content(match &result {
        Ok(text) => text.as_deref(),
        Err(error) => Some(error),
    });
}
