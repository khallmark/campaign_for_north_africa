use cna_sim::{
    official::state::{Calendar, FuelPoints, Side, Supplies},
    tabletop::{Game, Order, Piece, Setup},
};

fn game() -> Game {
    starting(1, 3)
}

#[test]
fn movement_charges_started_groups_once_and_rechecks_the_saved_mode() {
    use cna_sim::{
        official::state::{Mode, ToePoints},
        tabletop::MovementFuel,
    };
    let mut pieces = game().pieces;
    pieces[0].supplies = Some(Supplies {
        fuel: FuelPoints::whole(13),
        ..Default::default()
    });
    let mut g = Game::new(Setup {
        name: "Fuel".into(),
        mode: Some(Mode::DetailedLogisticsAbstractAir58),
        scenario: None,
        calendar: Calendar::new(1, 1).unwrap(),
        first: Side::Axis,
        seed: 1,
        pieces,
    })
    .unwrap();
    let order = |fuel| Order::Move {
        id: 1,
        to: "C4021".parse().unwrap(),
        fuel,
        movement: Some(MovementFuel {
            cp: ToePoints::new(11, 2).unwrap().0,
            toe: ToePoints::new(3, 2).unwrap(),
            rate: FuelPoints::whole(4),
            from_dump: false,
        }),
        note: "Motorized column".into(),
    };
    assert!(g.apply(order(Some(FuelPoints::whole(1)))).is_err());
    g.apply(order(None)).unwrap();
    assert_eq!(g.pieces[0].supplies.unwrap().fuel, FuelPoints::whole(1));
    assert_eq!(Game::load(&g.save()).unwrap(), g);
    let mut save: serde_json::Value = serde_json::from_str(&g.save()).unwrap();
    save["setup"]["mode"] = serde_json::to_value(Mode::Abstract32).unwrap();
    assert_eq!(
        Game::load(&save.to_string()).unwrap_err(),
        "§49 requires detailed logistics."
    );
}

#[test]
fn dumps_follow_the_origin_side_weather_and_week_not_the_destination() {
    use cna_sim::{
        official::state::{Mode, ToePoints},
        tabletop::{italy::Scenario, MovementFuel},
    };
    let mut pieces = game().pieces;
    pieces[0].hex = "C4321".parse().unwrap();
    let mut g = Game::new(Setup {
        name: "Dump".into(),
        mode: Some(Mode::Detailed),
        scenario: Some(Scenario::Graziani),
        calendar: Calendar::new(1, 1).unwrap(),
        first: Side::Axis,
        seed: 2026,
        pieces,
    })
    .unwrap();
    let drive = |to: &str, rate| Order::Move {
        id: 1,
        to: to.parse().unwrap(),
        fuel: None,
        movement: Some(MovementFuel {
            cp: ToePoints::whole(1).0,
            toe: ToePoints::whole(1),
            rate: FuelPoints::whole(rate),
            from_dump: true,
        }),
        note: "From local dump".into(),
    };
    let initial = g.clone();
    assert!(g.apply(drive("C4131", 1001)).is_err());
    assert_eq!(g, initial);
    g.apply(drive("C4131", 4)).unwrap();
    assert!(g.apply(drive("C4321", 4)).is_err());
    let mut axis = 996;
    let mut allied = 500;
    for stage in 1..=3 {
        if g.weather.as_ref().unwrap().is_hot() {
            axis -= axis / 20;
            allied -= allied / 20;
        }
        for portion in 1..=2 {
            g.apply(Order::EndTurn {
                note: "Done".into(),
            })
            .unwrap();
            if stage == 3 && portion == 2 {
                axis -= axis * 6 / 100;
                allied -= allied * 9 / 100;
            }
            for (hex, stock) in [("C4321", axis), ("C4131", allied)] {
                assert_eq!(
                    g.dumps
                        .iter()
                        .find(|d| d.hex.to_string() == hex)
                        .unwrap()
                        .fuel,
                    FuelPoints::whole(stock)
                );
            }
        }
        if stage < 3 {
            g.apply(Order::BeginStage {
                first: Side::Axis,
                note: "Ready".into(),
            })
            .unwrap();
        }
    }
    assert_eq!(Game::load(&g.save()).unwrap(), g);
}

fn starting(turn: u16, stage: u8) -> Game {
    Game::new(Setup {
        name: "Integration fixture — no historical deployment claim".into(),
        mode: None,
        scenario: None,
        calendar: Calendar::new(turn, stage).unwrap(),
        first: Side::Axis,
        seed: 97,
        pieces: [(1, Side::Axis, "C4020"), (2, Side::Commonwealth, "C3922")]
            .map(|(id, side, hex)| Piece {
                id,
                identity: format!("fixture-{id}"),
                side,
                hex: hex.parse().unwrap(),
                supplies: None,
                eliminated: false,
                dug_in: false,
            })
            .to_vec(),
    })
    .unwrap()
}

#[test]
fn italian_scenarios_run_their_own_calendar_and_replay_every_stage() {
    use cna_sim::{
        official::state::Mode,
        tabletop::{campaign::Claim, italy::Scenario},
    };
    for (scenario, stages) in [(Scenario::Graziani, 18), (Scenario::ItalianCampaign, 60)] {
        let mut g = Game::new(Setup {
            name: scenario.title().into(),
            mode: Some(Mode::DetailedLogisticsAbstractAir58),
            scenario: Some(scenario),
            calendar: Calendar::new(1, 1).unwrap(),
            first: Side::Commonwealth,
            pieces: game().pieces,
            seed: 2026,
        })
        .unwrap();
        assert_eq!(g.initiative, Some(Side::Axis));
        assert_eq!(g.active, Side::Commonwealth);
        let mut occupation = vec![None; scenario.objectives().len()];
        occupation[0] = Some(Side::Axis);
        let score = Order::Campaign {
            claim: Claim::Italy {
                occupation,
                isolated: false,
            },
            note: "Supply confirmed".into(),
        };
        let advance = Order::BeginStage {
            first: Side::Axis,
            note: "Order chosen".into(),
        };
        for n in 1..=stages {
            let winner = g.initiative;
            for _ in 0..2 {
                assert!(g.apply(score.clone()).is_err());
                g.apply(Order::EndTurn {
                    note: "Resolved".into(),
                })
                .unwrap();
            }
            if n % 3 != 0 {
                assert_eq!(g.initiative, winner);
            }
            if n < stages {
                g.apply(advance.clone()).unwrap();
            }
        }
        assert_eq!(
            g.log.iter().filter(|s| s.contains("Weather ")).count(),
            stages
        );
        assert_eq!(
            g.log
                .iter()
                .filter(|s| s.contains("initiative: Italy"))
                .count(),
            stages / 3 - 1
        );
        assert!(g.ready_to_score());
        assert!(g.apply(advance).is_err());
        assert!(g
            .apply(Order::Campaign {
                claim: Claim::Points(Default::default()),
                note: "Wrong scoring rules".into()
            })
            .is_err());
        g.apply(score).unwrap();
        assert_eq!(g.winner, Some(Side::Axis));
        assert_eq!(Game::load(&g.save()).unwrap(), g);
    }
}

#[test]
fn replay_validates_commitments_and_preserves_legacy_orders() {
    let mut g = game();
    g.apply(Order::Combat {
        attacker: 1,
        defender: 2,
        allocation: None,
        attacker_lost: false,
        defender_lost: true,
        note: "Manual resolution".into(),
    })
    .unwrap();
    let legacy = g.save();
    assert!(!legacy.contains("allocation"));
    assert!(!legacy.contains("\"mode\""));
    assert_eq!(Game::load(&legacy).unwrap().save(), legacy);
    let mut save: serde_json::Value = serde_json::from_str(&legacy).unwrap();
    save["orders"][0]["allocation"] = serde_json::json!({
        "fire": "anti_armor", "attack": [[5, 0]], "defense": []
    });
    assert!(Game::load(&save.to_string()).is_err());
    save["orders"][0]["allocation"]["attack"][0][1] = 3.into();
    let restored = Game::load(&save.to_string()).unwrap();
    assert!(restored
        .log
        .last()
        .unwrap()
        .contains("Anti-armor · 15 raw → 2 actual"));
    assert!(restored.pieces[1].eliminated);
}

#[test]
fn campaign_runs_all_333_stages_then_scores_and_replays_a_draw() {
    use cna_sim::tabletop::campaign::{Claim, Scorecard};
    let mut g = starting(1, 1);
    let mut card = Scorecard::default();
    card.occupation[7] = Some(Side::Axis); // Tobruk 200
    card.occupation[9] = Some(Side::Commonwealth); // Benghazi 100
    card.commonwealth_replacements = 99;
    card.withdrawals = vec![7]; // 3 points capped, one return costs 2
    card.returns = 1;
    let score = Order::Campaign {
        claim: Claim::Points(card),
        note: "Verified stocks".into(),
    };
    for stage in 1..=333 {
        for _ in 0..2 {
            assert!(g.apply(score.clone()).is_err());
            g.apply(Order::EndTurn {
                note: "Done".into(),
            })
            .unwrap();
        }
        if stage < 333 {
            g.apply(Order::BeginStage {
                first: Side::Axis,
                note: "Checked".into(),
            })
            .unwrap();
        }
    }
    assert!(g.ready_to_score());
    g.apply(score).unwrap();
    assert!(g.finished());
    assert_eq!(g.winner, None);
    assert!(g.log.last().unwrap().contains("Draw"));
    assert!(g.apply(Order::Concede {}).is_err());
    assert_eq!(Game::load(&g.save()).unwrap(), g);
}

#[test]
fn campaign_supply_victories_respect_turn_and_truck_limits() {
    use cna_sim::tabletop::campaign::Claim;
    let claim = |claim| Order::Campaign {
        claim,
        note: "Both sides verified the route".into(),
    };
    let cutoff = |shortest_route| claim(Claim::AxisCutOff { shortest_route });
    assert!(starting(34, 3).apply(cutoff(None)).is_err());
    let mut g = starting(35, 1);
    assert!(g.apply(cutoff(Some(60))).is_err());
    g.apply(cutoff(Some(61))).unwrap();
    assert_eq!(g.winner, Some(Side::Commonwealth));
    assert_eq!(Game::load(&g.save()).unwrap(), g);
    let delta = |longest_route| claim(Claim::Delta { longest_route });
    for start in [1, 3] {
        let mut g = starting(26, start);
        for stage in start..=3 {
            for _ in 0..2 {
                assert!(g.apply(delta(90)).is_err());
                g.apply(Order::EndTurn {
                    note: "Checked".into(),
                })
                .unwrap();
            }
            if stage < 3 {
                g.apply(Order::BeginStage {
                    first: Side::Axis,
                    note: "Checked".into(),
                })
                .unwrap();
            }
        }
        assert!(g.apply(delta(91)).is_err());
        assert_eq!(g.apply(delta(90)).is_ok(), start == 1);
    }
}

#[test]
fn campaign_ratios_include_exact_boundaries() {
    use cna_sim::tabletop::campaign::{Claim, Scorecard};
    for (a, c, expected) in [
        (0, 0, "Draw"),
        (3, 2, "Axis marginal victory"),
        (2, 5, "Commonwealth decisive victory"),
        (5, 2, "Axis decisive victory"),
        (6, 2, "Axis smashing victory"),
        (0, 1, "Commonwealth smashing victory"),
    ] {
        let mut g = starting(111, 3);
        for _ in 0..2 {
            g.apply(Order::EndTurn {
                note: "Checked".into(),
            })
            .unwrap();
        }
        g.apply(Order::Campaign {
            claim: Claim::Points(Scorecard {
                axis_replacements: a,
                commonwealth_replacements: c,
                ..Default::default()
            }),
            note: "Verified".into(),
        })
        .unwrap();
        assert_eq!(g.result.unwrap().title, expected);
    }
}

#[test]
fn hotseat_round_trip_keeps_orders_exact_stock_dice_and_finished_result() {
    let mut game = game();
    game.apply(Order::Supplies {
        id: 1,
        supplies: Supplies {
            fuel: FuelPoints::new(7, 2).unwrap(),
            ..Supplies::default()
        },
        note: "Setup ledger".into(),
    })
    .unwrap();
    game.apply(Order::Move {
        id: 1,
        to: "C4021".parse().unwrap(),
        fuel: Some(FuelPoints::new(2, 3).unwrap()),
        movement: None,
        note: "Player-adjudicated movement".into(),
    })
    .unwrap();
    assert_eq!(
        game.pieces[0].supplies.unwrap().fuel,
        FuelPoints::new(17, 6).unwrap()
    );
    assert_eq!(game.pieces[0].hex.to_string(), "C4021");
    game.apply(Order::Roll {}).unwrap();
    let mut restored = Game::load(&game.save()).unwrap();
    assert_eq!(restored, game);
    game.apply(Order::Roll {}).unwrap();
    restored.apply(Order::Roll {}).unwrap();
    assert_eq!(restored, game);
    game.apply(Order::EndTurn {
        note: "Axis phases complete".into(),
    })
    .unwrap();
    assert_eq!(game.active, Side::Commonwealth);
    assert_eq!(game.calendar, Calendar::new(1, 3).unwrap());
    game.apply(Order::DigIn {
        id: 2,
        delta: false,
        note: "Construction adjudicated".into(),
    })
    .unwrap();
    game.apply(Order::EndTurn {
        note: "Commonwealth phases complete".into(),
    })
    .unwrap();
    assert!(game.awaiting_stage);
    game.apply(Order::BeginStage {
        first: Side::Commonwealth,
        note: "New week: initiative, convoy and preliminary phases adjudicated".into(),
    })
    .unwrap();
    assert_eq!(game.calendar, Calendar::new(2, 1).unwrap());
    assert_eq!(game.active, Side::Commonwealth);
    game.apply(Order::Combat {
        attacker: 2,
        defender: 1,
        allocation: None,
        attacker_lost: false,
        defender_lost: true,
        note: "Result adjudicated from rulebook".into(),
    })
    .unwrap();
    assert!(game.pieces[0].eliminated);
    assert!(!game.pieces[1].eliminated);
    assert_eq!(
        game.winner, None,
        "Elimination is not a scenario victory check"
    );
    game.apply(Order::EndTurn {
        note: "Phases complete".into(),
    })
    .unwrap();
    game.apply(Order::Concede {}).unwrap();
    assert_eq!(game.winner, Some(Side::Commonwealth));
    assert_eq!(Game::load(&game.save()).unwrap(), game);
    let before = game.clone();
    assert!(game.apply(Order::Roll {}).is_err());
    assert_eq!(game, before);
}

#[test]
fn invalid_orders_and_saves_cannot_change_position_or_skip_both_players() {
    let mut game = game();
    for order in [
        Order::Move {
            id: 2,
            to: "C3921".parse().unwrap(),
            fuel: None,
            movement: None,
            note: "Wrong side".into(),
        },
        Order::Move {
            id: 1,
            to: "C4021".parse().unwrap(),
            fuel: Some(FuelPoints::whole(1)),
            movement: None,
            note: "Unknown stock".into(),
        },
        Order::Move {
            id: 1,
            to: "C9999".parse().unwrap(),
            fuel: None,
            movement: None,
            note: "Outside geometry".into(),
        },
        Order::DigIn {
            id: 1,
            delta: false,
            note: String::new(),
        },
        Order::BeginStage {
            first: Side::Axis,
            note: "Too soon".into(),
        },
        Order::Combat {
            attacker: 1,
            defender: 1,
            allocation: None,
            attacker_lost: true,
            defender_lost: true,
            note: "Own counter".into(),
        },
    ] {
        let before = game.clone();
        assert!(game.apply(order).is_err());
        assert_eq!(game, before);
    }
    game.apply(Order::Supplies {
        id: 1,
        supplies: Supplies {
            fuel: FuelPoints::whole(2),
            ..Supplies::default()
        },
        note: "Ledger".into(),
    })
    .unwrap();
    let before = game.clone();
    assert!(game
        .apply(Order::Move {
            id: 1,
            to: "C4021".parse().unwrap(),
            fuel: Some(FuelPoints::new(5, 2).unwrap()),
            movement: None,
            note: "Insufficient stock".into()
        })
        .is_err());
    assert_eq!(game, before);
    let mut save: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    save["orders"][0]["id"] = 2.into();
    assert!(Game::load(&save.to_string()).is_err());
    game.apply(Order::EndTurn {
        note: "Complete".into(),
    })
    .unwrap();
    game.apply(Order::EndTurn {
        note: "Complete".into(),
    })
    .unwrap();
    let before = game.clone();
    assert!(game
        .apply(Order::EndTurn {
            note: "Cannot double end".into()
        })
        .is_err());
    assert_eq!(game, before);
}
