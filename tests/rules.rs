use hex_harbor::board::{distance, neighbors, Mode, Terrain};
use hex_harbor::rules::{Action, Game, TradeDisposition};

fn voyage(mode: Mode, seats: usize) -> Game {
    Game::new(
        mode,
        12,
        (0..seats).map(|seat| format!("Seat {seat}")).collect(),
    )
    .unwrap()
}

#[test]
fn axial_graph_is_reciprocal_and_has_the_expected_degree() {
    for mode in Mode::ALL {
        let game = voyage(mode, 6);
        assert_eq!(game.tiles.len(), 37);
        assert_eq!(
            game.tiles.iter().filter(|tile| tile.dock.is_some()).count(),
            6
        );
        for tile in &game.tiles {
            let actual: Vec<_> = neighbors(tile, &game.tiles).collect();
            let expected = game
                .tiles
                .iter()
                .filter(|other| {
                    let x = i16::from(tile.q - other.q);
                    let z = i16::from(tile.r - other.r);
                    (x.abs() + (x + z).abs() + z.abs()) / 2 == 1
                })
                .count();
            assert_eq!(actual.len(), expected);
            for id in actual {
                assert!(
                    neighbors(&game.tiles[id as usize], &game.tiles).any(|back| back == tile.id)
                );
            }
        }
    }
}

#[test]
fn fog_and_hidden_holds_do_not_change_other_projections() {
    let base = voyage(Mode::Soundings, 3).apply(0, &Action::Load).unwrap();
    let mut hidden = base.clone();
    hidden
        .tiles
        .iter_mut()
        .find(|tile| tile.fog)
        .unwrap()
        .terrain = Terrain::Reef;
    hidden.players[0].cargo = [0, 1, 0];
    hidden.reserve[0] += 1;
    hidden.reserve[1] -= 1;
    hidden.check_invariants().unwrap();
    assert_eq!(base.observe(None), hidden.observe(None));
    assert_eq!(base.observe(Some(1)), hidden.observe(Some(1)));
    assert_ne!(base.observe(Some(0)).cargo, hidden.observe(Some(0)).cargo);
}

#[test]
fn a_survey_requires_adjacent_fog_and_reveals_it_for_everyone() {
    let base = voyage(Mode::Soundings, 3);
    let survey = base
        .legal(0)
        .into_iter()
        .find(|action| matches!(action, Action::Survey { .. }))
        .unwrap();
    let Action::Survey { tile } = survey else {
        unreachable!()
    };
    let changed = base.apply(0, &survey).unwrap();
    assert_eq!(changed.points, 2);
    assert_eq!(
        (changed.players[0].score, changed.players[0].progress),
        (3, 1)
    );
    assert!(base.observe(None).tiles[tile as usize].terrain.is_none());
    assert!(changed.observe(None).tiles[tile as usize].terrain.is_some());
    assert!(changed.apply(0, &survey).is_err());
}

#[test]
fn rounds_and_cutoff_are_exact_with_two_or_six_captains() {
    for count in [2, 6] {
        let mut game = voyage(Mode::Freight, count);
        for turn in 0..15 * count {
            assert_eq!(game.active as usize, turn % count);
            assert_eq!(game.round as usize, turn / count + 1);
            game = game.apply(game.active, &Action::Anchor).unwrap();
        }
        assert_eq!(game.winners, Some((0..count as u8).collect()));
        assert!(game.apply(0, &Action::Load).is_err());
    }
}

#[test]
fn offers_counter_atomically_and_cannot_double_spend() {
    let game = voyage(Mode::Freight, 3)
        .apply(0, &Action::Load)
        .unwrap()
        .apply(0, &Action::Anchor)
        .unwrap()
        .apply(1, &Action::Load)
        .unwrap();
    let offer = Action::Offer {
        to: 0,
        give: [0, 1, 0],
        take: [1, 0, 0],
    };
    let game = game.apply(1, &offer).unwrap().apply(1, &offer).unwrap();
    assert!(game.observe(None).offers.is_empty());
    assert!(game.observe(Some(2)).offers.is_empty());
    assert_eq!(game.observe(Some(0)).offers.len(), 2);
    let game = game
        .apply(
            0,
            &Action::Counter {
                id: 1,
                give: [1, 0, 0],
                take: [0, 1, 0],
            },
        )
        .unwrap();
    assert_eq!(
        game.trade_history[0].disposition,
        TradeDisposition::Countered
    );
    assert_eq!(game.offers[1].previous, Some(1));
    assert!(game.apply(0, &Action::Accept { id: 3 }).is_err());
    let game = game.apply(1, &Action::Accept { id: 3 }).unwrap();
    assert_eq!(game.players[0].cargo, [0, 1, 0]);
    assert_eq!(game.players[1].cargo, [1, 0, 0]);
    assert!(game.apply(0, &Action::Accept { id: 2 }).is_err());
    let game = game.apply(1, &Action::Anchor).unwrap();
    assert!(game.offers.is_empty());
    assert_eq!(
        game.trade_history.last().unwrap().disposition,
        TradeDisposition::Expired
    );
}

#[test]
fn insufficient_points_leave_the_authoritative_input_unchanged() {
    let mut game = voyage(Mode::Freight, 2).apply(0, &Action::Load).unwrap();
    let start = game.players[0].tile;
    let target = game.tiles.iter().find(|t| {
        t.terrain == Terrain::Reef
            && distance(
                t.q,
                t.r,
                game.tiles[start as usize].q,
                game.tiles[start as usize].r,
            ) == 1
    });
    if let Some(target) = target {
        game.points = 1;
        let snapshot = game.clone();
        assert!(game.apply(0, &Action::Sail { to: target.id }).is_err());
        assert_eq!(game, snapshot);
    } else {
        game.points = 0;
        assert!(game.apply(0, &Action::Load).is_err());
    }
}
