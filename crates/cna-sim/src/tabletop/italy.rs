//! SC21 §§60.22–23, 60.81–82. Occupation is an attestation of eligible supply,
//! not just the presence of a counter in the objective hex.
use super::{campaign::ResultSummary, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    Graziani,
    ItalianCampaign,
}

const OFFENSIVE: [&str; 12] = [
    "Alexandria",
    "Cairo",
    "Mersa Matruh",
    "Siwa",
    "Sidi Barrani",
    "Sollum",
    "Fort Maddalena",
    "Giarabub",
    "Halfaya Pass",
    "Bardia",
    "Sidi Omar",
    "Tobruk",
];
const CAMPAIGN: [&str; 8] = [
    "Mersa Matruh",
    "Tobruk",
    "Derna",
    "Giarabub",
    "Siwa",
    "Benghazi",
    "Agadabia",
    "Mersa Brega",
];
// Italian / Commonwealth VP in printed table order.
const POINTS: [(u16, u16); CAMPAIGN.len()] = [
    (100, 0),
    (50, 25),
    (20, 30),
    (10, 10),
    (10, 10),
    (10, 50),
    (10, 50),
    (0, 50),
];

impl Scenario {
    pub fn title(self) -> &'static str {
        match self {
            Self::Graziani => "Graziani's Offensive",
            Self::ItalianCampaign => "The Italian Campaign",
        }
    }

    pub fn last_turn(self) -> u16 {
        match self {
            Self::Graziani => 6,
            Self::ItalianCampaign => 20,
        }
    }

    pub fn objectives(self) -> &'static [&'static str] {
        match self {
            Self::Graziani => &OFFENSIVE,
            Self::ItalianCampaign => &CAMPAIGN,
        }
    }

    pub fn guidance(self) -> &'static str {
        match self {
            Self::Graziani => "§60.81 · Count only supplied combat units. Italian convoy: from any Map D hex for Alexandria or Cairo (any city hex), from Tobruk for all other objectives. Commonwealth: trace a truck convoy back to Alexandria or Cairo.",
            Self::ItalianCampaign => "§60.82 · Count only combat units with a non-parenthesized Close Assault Rating. Trace supply within one Game-Turn to a supply dump or city that can ultimately trace to Tripoli (Italian) or Cairo (Commonwealth).",
        }
    }

    pub fn resolve(
        self,
        occupation: &[Option<Side>],
        isolated: bool,
    ) -> Result<ResultSummary, &'static str> {
        if occupation.len() != self.objectives().len() {
            return Err("Provide one occupation entry per scenario objective.");
        }
        match self {
            Self::Graziani if isolated => Err("Italian isolation applies only in §60.82."),
            Self::Graziani => Ok(offensive(occupation)),
            Self::ItalianCampaign if isolated && occupation.contains(&Some(Side::Axis)) => {
                Err("An isolated Italian force cannot hold a supplied objective.")
            }
            Self::ItalianCampaign if isolated => Ok(ResultSummary {
                winner: Some(Side::Commonwealth),
                title: "Commonwealth strategic victory".into(),
                detail: "§60.82 · No Italian combat unit can trace an on-map supply line.".into(),
            }),
            Self::ItalianCampaign => Ok(points(occupation)),
        }
    }
}

fn offensive(occupation: &[Option<Side>]) -> ResultSummary {
    let holds = |side, places: &[&str]| {
        places.iter().all(|place| {
            OFFENSIVE
                .iter()
                .zip(occupation)
                .any(|(name, owner)| name == place && *owner == Some(side))
        })
    };
    let italian = if holds(Side::Axis, &["Alexandria"]) || holds(Side::Axis, &["Cairo"]) {
        Some("Italian strategic victory")
    } else if holds(Side::Axis, &["Mersa Matruh", "Siwa"]) {
        Some("Italian decisive victory")
    } else if holds(
        Side::Axis,
        &["Sidi Barrani", "Sollum", "Fort Maddalena", "Giarabub"],
    ) {
        Some("Italian tactical victory")
    } else {
        None
    };
    let commonwealth = if holds(Side::Commonwealth, &["Tobruk"]) {
        Some("Commonwealth strategic victory")
    } else if holds(
        Side::Commonwealth,
        &["Bardia", "Fort Maddalena", "Sidi Omar", "Sollum", "Siwa"],
    ) {
        Some("Commonwealth decisive victory")
    } else if holds(Side::Commonwealth, &["Sollum", "Halfaya Pass", "Siwa"]) {
        Some("Commonwealth tactical victory")
    } else {
        None
    };
    let (winner, title, detail) = match (italian, commonwealth) {
        (Some(i), Some(c)) => (
            None,
            "Unresolved",
            format!("{i} and {c} both qualify. No precedence is specified."),
        ),
        (Some(i), None) => (
            Some(Side::Axis),
            i,
            "Italian objectives held in supply.".into(),
        ),
        (None, Some(c)) => (
            Some(Side::Commonwealth),
            c,
            "Commonwealth objectives held in supply.".into(),
        ),
        (None, None) => (
            None,
            "No victory",
            "Neither side met a victory condition.".into(),
        ),
    };
    ResultSummary {
        winner,
        title: title.into(),
        detail: format!("§60.81 · {detail}"),
    }
}

fn points(occupation: &[Option<Side>]) -> ResultSummary {
    let (mut italian, mut commonwealth) = (0, 0);
    for (owner, (i, c)) in occupation.iter().zip(POINTS) {
        match owner {
            Some(Side::Axis) => italian += i,
            Some(Side::Commonwealth) => commonwealth += c,
            None => (),
        }
    }
    let (winner, title) = match italian.cmp(&commonwealth) {
        std::cmp::Ordering::Greater => (Some(Side::Axis), "Italian victory"),
        std::cmp::Ordering::Less => (Some(Side::Commonwealth), "Commonwealth victory"),
        std::cmp::Ordering::Equal => (None, "Draw"),
    };
    ResultSummary {
        winner,
        title: title.into(),
        detail: format!("§60.82 · Italian {italian} VP · Commonwealth {commonwealth} VP."),
    }
}

#[cfg(test)]
mod tests {
    use super::{Scenario::*, Side::*};

    #[test]
    fn offensive_requires_each_supplied_objective() {
        for (side, indices, title) in [
            (Axis, &[0][..], "Italian strategic victory"),
            (Axis, &[1], "Italian strategic victory"),
            (Axis, &[2, 3], "Italian decisive victory"),
            (Axis, &[4, 5, 6, 7], "Italian tactical victory"),
            (Commonwealth, &[3, 5, 8], "Commonwealth tactical victory"),
            (
                Commonwealth,
                &[3, 5, 6, 9, 10],
                "Commonwealth decisive victory",
            ),
            (Commonwealth, &[11], "Commonwealth strategic victory"),
        ] {
            let mut card = [None; 12];
            for &index in indices {
                card[index] = Some(side);
            }
            let result = Graziani.resolve(&card, false).unwrap();
            assert_eq!(result.winner, Some(side));
            assert_eq!(result.title, title);
            for &index in indices {
                let mut missing = card;
                missing[index] = None;
                assert_eq!(Graziani.resolve(&missing, false).unwrap().winner, None);
            }
        }
    }

    #[test]
    fn opposing_awards_have_no_tiebreak_even_at_different_levels() {
        let mut card = [None; 12];
        card[2..4].fill(Some(Axis));
        card[11] = Some(Commonwealth);
        let result = Graziani.resolve(&card, false).unwrap();
        assert_eq!(result.winner, None);
        assert_eq!(result.title, "Unresolved");
        assert!(result.detail.contains("Italian decisive victory"));
        assert!(result.detail.contains("Commonwealth strategic victory"));
    }

    #[test]
    fn campaign_uses_asymmetric_points_and_no_ratio_levels() {
        let mut card = [None; 8];
        card[0] = Some(Axis);
        card[5..].fill(Some(Commonwealth));
        assert_eq!(
            ItalianCampaign.resolve(&card, false).unwrap().title,
            "Commonwealth victory"
        );
        card[7] = Some(Axis); // Mersa Brega scores zero for Italy.
        assert_eq!(ItalianCampaign.resolve(&card, false).unwrap().winner, None);
        card[1] = Some(Axis);
        assert_eq!(
            ItalianCampaign.resolve(&card, false).unwrap().title,
            "Italian victory"
        );
    }

    #[test]
    fn isolation_requires_a_consistent_campaign_attestation() {
        assert!(Graziani.resolve(&[None; 12], true).is_err());
        assert!(ItalianCampaign.resolve(&[None; 7], true).is_err());
        assert!(ItalianCampaign.resolve(&[Some(Axis); 8], true).is_err());
        let result = ItalianCampaign.resolve(&[None; 8], true).unwrap();
        assert_eq!(result.winner, Some(Commonwealth));
        assert_eq!(result.title, "Commonwealth strategic victory");
    }
}
