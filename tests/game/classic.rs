use app::game::RuleId::*;
use app::game::{Command, Mode, Pending, Phase, TurnStatus, legal_moves};

use crate::support::*;

#[test]
fn starting_locks_config_deals_one_card_each_and_starts_after_the_dealer() {
    let outcome = start(&[A, B], &[Classic5, Classic3, Classic8, ClassicX2, Classic9, Classic4]);
    let state = &outcome.state;

    assert!(state.config_locked);
    assert!(state.round_scores.is_empty());
    assert_eq!(state.round_number, 1);
    assert_eq!(tableau(state, A), [Classic5]);
    assert_eq!(tableau(state, B), [Classic3]);
    assert_eq!(state.current_player_id.as_deref(), Some(B));
    assert_eq!(state.phase, Phase::WaitingForDecision);
    assert!(has(&outcome.events, "GAME_STARTED"));
    assert!(has(&outcome.events, "ROUND_STARTED"));
}

#[test]
fn legal_moves_are_derived_server_side() {
    let state = start(&[A, B], &[Classic5, Classic3, Classic8]).state;

    let bob = legal_moves(&state, B);
    assert!(bob.can_hit && bob.can_stay);

    let alice = legal_moves(&state, A);
    assert!(!alice.can_hit && !alice.can_stay);
}

#[test]
fn hit_draws_one_card_and_passes_the_turn() {
    let state = start(&[A, B], &[Classic5, Classic3, Classic8, ClassicX2]).state;

    let outcome = act(&state, B, Command::Hit);
    assert_eq!(tableau(&outcome.state, B), [Classic3, Classic8]);
    assert!(has(&outcome.events, "NUMBER_ADDED"));
    assert_eq!(outcome.state.current_player_id.as_deref(), Some(A));

    let state = act(&outcome.state, A, Command::Stay).state;
    assert_eq!(status(&state, A), TurnStatus::Stayed);
    assert_eq!(state.current_player_id.as_deref(), Some(B));
}

#[test]
fn keeps_final_cards_visible_until_any_player_starts_the_next_round() {
    let state = start(&[A, B], &[Classic5, Classic3, Classic8, ClassicX2]).state;
    let state = act(&state, B, Command::Stay).state;
    let outcome = act(&state, A, Command::Stay);
    let state = outcome.state;

    assert!(has(&outcome.events, "ROUND_ENDED"));
    assert_eq!(round_scores(&outcome.events), [(A.into(), 5), (B.into(), 3)].into());
    assert_eq!(state.player(A).total_score, 5);
    assert_eq!(state.round_scores[0].scores, [(A.into(), 5), (B.into(), 3)].into());
    assert_eq!(state.phase, Phase::RoundScoring);
    assert_eq!(tableau(&state, A), [Classic5]);
    assert_eq!(tableau(&state, B), [Classic3]);

    let state = act(&state, B, Command::StartNextRound).state;
    assert_eq!(state.round_number, 2);
    assert_eq!(state.dealer_player_id, B);
    assert!(is_dealing_or_deciding(&state));
    assert_eq!(status(&state, A), TurnStatus::Playing);
}

#[test]
fn a_duplicate_number_busts_without_second_chance() {
    let state = start(&[A, B], &[Classic9, Classic4, Classic4, Classic6]).state;
    let state = act(&state, B, Command::Hit).state;

    assert_eq!(status(&state, B), TurnStatus::Busted);
    assert_eq!(tableau(&state, B), [Classic4, Classic4]);
    assert_eq!(state.current_player_id.as_deref(), Some(A));
}

#[test]
fn illegal_commands_are_rejected() {
    let state = start(&[A, B], &[Classic5, Classic3, Classic8]).state;
    assert!(rejection(&state, A, Command::Hit).contains("Not your turn"));
    assert!(rejection(&state, A, Command::Stay).contains("Not your turn"));
    assert!(rejection(&state, B, Command::StartNextRound).contains("requires phase ROUND_SCORING"));

    let lobby_state = lobby(&[A, B], config(Mode::Classic));
    let set = Command::SetConfig {
        config: config(Mode::Vengeance),
    };
    assert!(rejection(&lobby_state, B, set).contains("Only the host"));

    let mut bad = config(Mode::Classic);
    bad.target_score = 0;
    assert!(rejection(&lobby_state, A, Command::SetConfig { config: bad }).contains("Invalid configuration"));

    let solo = lobby(&[A], config(Mode::Classic));
    assert!(rejection(&solo, A, Command::StartGame).contains("At least 2 players"));
}

#[test]
fn second_chance_protects_against_a_duplicate() {
    let state = start(&[A, B], &[Classic8, ClassicSecondChance, Classic4, Classic4]).state;
    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, A, Command::Stay).state;
    let outcome = act(&state, B, Command::Hit);

    assert!(has(&outcome.events, "SECOND_CHANCE_USED"));
    assert_eq!(tableau(&outcome.state, B), [Classic4]);
    assert_eq!(status(&outcome.state, B), TurnStatus::Playing);
}

#[test]
fn an_extra_second_chance_is_passed_to_an_eligible_player() {
    let deck = [
        Classic5,
        ClassicSecondChance,
        Classic7,
        Classic9,
        Classic10,
        ClassicSecondChance,
    ];
    let state = start(&[A, B, C], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, C, Command::Hit).state;
    let state = act(&state, A, Command::Stay).state;
    let state = act(&state, B, Command::Hit).state;

    let Some(Pending::Action(pending)) = &state.pending else {
        panic!("expected an action")
    };
    assert_eq!(pending.valid_target_ids, [C]);

    let outcome = act(&state, B, target(C));
    assert!(tableau(&outcome.state, C).contains(&ClassicSecondChance));
    assert!(has(&outcome.events, "SECOND_CHANCE_PASSED"));
}

#[test]
fn an_extra_second_chance_is_discarded_when_nobody_can_take_it() {
    let mut state = start(
        &[A, B, C],
        &[Classic5, ClassicSecondChance, Classic7, ClassicSecondChance],
    )
    .state;
    set_status(&mut state, A, TurnStatus::Stayed);
    set_status(&mut state, C, TurnStatus::Busted);

    let outcome = act(&state, B, Command::Hit);
    let state = outcome.state;

    assert_eq!(tableau(&state, B), [ClassicSecondChance]);
    assert_eq!(
        state
            .discard_pile
            .iter()
            .filter(|&&id| state.rule(id) == ClassicSecondChance)
            .count(),
        1
    );
    assert!(outcome.events.iter().any(|event| matches!(
        event,
        app::game::GameEvent::SecondChancePassed { to_player_id: None, .. }
    )));
}

#[test]
fn the_round_ends_when_everyone_busts() {
    let state = start(&[A, B], &[Classic8, Classic4, Classic4, Classic8]).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, A, Command::Hit);

    assert!(has(&outcome.events, "ROUND_ENDED"));
    assert!(round_scores(&outcome.events).values().all(|&score| score == 0));
    assert_eq!(outcome.state.phase, Phase::RoundScoring);
    assert_eq!(tableau(&outcome.state, A), [Classic8, Classic8]);
}

#[test]
fn the_discard_pile_is_reshuffled_when_the_deck_runs_out() {
    let state = start(&[A, B], &[Classic5, Classic4]).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Hit).state;
    assert_eq!(state.phase, Phase::RoundScoring);

    let outcome = act(&state, B, Command::StartNextRound);
    let reshuffled = outcome
        .events
        .iter()
        .any(|event| matches!(event, app::game::GameEvent::CardDrawn { reshuffled: true, .. }));
    assert!(reshuffled);
    assert_eq!(outcome.state.round_number, 2);
}

#[test]
fn a_unique_leader_at_the_target_wins() {
    let mut cfg = config(Mode::Classic);
    cfg.target_score = 10;
    let state = start_with(&[A, B], &[Classic10, Classic9], cfg).state;
    let state = act(&state, B, Command::Stay).state;
    let outcome = act(&state, A, Command::Stay);

    assert!(outcome.events.iter().any(|event| matches!(
        event,
        app::game::GameEvent::GameEnded { winner_player_id } if winner_player_id == A
    )));
    assert_eq!(outcome.state.phase, Phase::GameOver);
    assert_eq!(outcome.state.player(A).total_score, 10);
}

#[test]
fn the_host_can_play_again_with_the_same_players_and_config() {
    let mut cfg = config(Mode::Classic);
    cfg.target_score = 10;
    let state = start_with(&[A, B], &[Classic10, Classic9], cfg.clone()).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Stay).state;
    assert_eq!(state.phase, Phase::GameOver);

    assert!(rejection(&state, B, Command::PlayAgain).contains("Only the host"));

    let replay = act_with_deck(&state, A, Command::PlayAgain, &[Classic4, Classic3, Classic8]).state;
    assert_eq!(
        replay
            .players
            .iter()
            .map(|player| player.total_score)
            .collect::<Vec<_>>(),
        [0, 0]
    );
    assert!(replay.round_scores.is_empty());
    assert_eq!(replay.config, cfg);
    assert!(replay.config_locked);
    assert_eq!(replay.round_number, 1);
    assert_eq!(replay.phase, Phase::WaitingForDecision);
}

#[test]
fn tied_leaders_above_the_target_keep_playing() {
    let mut cfg = config(Mode::Classic);
    cfg.target_score = 5;
    let state = start_with(&[A, B], &[Classic6, Classic6, Classic7, Classic8], cfg).state;
    let state = act(&state, B, Command::Stay).state;
    let outcome = act(&state, A, Command::Stay);

    assert!(!has(&outcome.events, "GAME_ENDED"));
    assert_eq!(outcome.state.phase, Phase::RoundScoring);

    let state = act(&outcome.state, B, Command::StartNextRound).state;
    assert_eq!(state.round_number, 2);
}

#[test]
fn freeze_targets_active_players_and_freezes_the_chosen_one() {
    let state = start(&[A, B], &[Classic9, Classic3, ClassicFreeze, Classic6]).state;
    let state = act(&state, B, Command::Hit).state;

    let Some(Pending::Action(pending)) = &state.pending else {
        panic!("expected an action")
    };
    assert_eq!(pending.rule_id, ClassicFreeze);
    assert_eq!(pending.valid_target_ids, [A, B]);
    assert_eq!(state.phase, Phase::WaitingForAction);
    assert_eq!(legal_moves(&state, B).pending_action.unwrap().valid_target_ids, [A, B]);

    let outcome = act(&state, B, target(A));
    assert!(has(&outcome.events, "PLAYER_FROZEN"));
    assert_eq!(status(&outcome.state, A), TurnStatus::Frozen);
    assert!(legal_moves(&outcome.state, B).can_hit);
}

#[test]
fn the_last_active_player_confirms_freeze_on_themselves() {
    let state = start(&[A, B], &[Classic9, Classic3, ClassicFreeze]).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Hit).state;

    let outcome = act(&state, A, target(A));
    assert!(has(&outcome.events, "PLAYER_FROZEN"));
    assert!(has(&outcome.events, "ROUND_ENDED"));
    assert_eq!(round_scores(&outcome.events)[A], 9);
}

#[test]
fn flip_three_forces_three_draws_on_the_target() {
    let deck = [
        Classic9,
        Classic3,
        ClassicFlipThree,
        Classic6,
        Classic2,
        Classic5,
        Classic11,
    ];
    let state = start(&[A, B], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));

    assert!(has(&outcome.events, "FORCED_DRAW_STARTED"));
    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert_eq!(tableau(&outcome.state, A), [Classic9, Classic6, Classic2, Classic5]);
    assert_eq!(outcome.state.current_player_id.as_deref(), Some(A));
    assert_eq!(outcome.state.phase, Phase::WaitingForDecision);
}

#[test]
fn busting_during_flip_three_stops_it_and_discards_deferred_actions() {
    let deck = [Classic9, Classic3, ClassicFlipThree, Classic6, ClassicFreeze, Classic6];
    let state = start(&[A, B], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));

    assert!(has(&outcome.events, "PLAYER_BUSTED"));
    assert_eq!(count(&outcome.events, "FORCED_DRAW_STEP"), 3);
    assert!(!has(&outcome.events, "PLAYER_FROZEN"));
    assert!(outcome.state.resolution_zone.is_empty());
    assert!(outcome.state.pending.is_none());
}

#[test]
fn second_chance_drawn_during_flip_three_protects_a_later_duplicate() {
    let deck = [
        Classic9,
        Classic3,
        ClassicFlipThree,
        Classic6,
        ClassicSecondChance,
        Classic6,
    ];
    let state = start(&[A, B], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));

    assert_eq!(tableau(&outcome.state, A), [Classic9, Classic6]);
    assert_eq!(status(&outcome.state, A), TurnStatus::Playing);
    assert!(has(&outcome.events, "SECOND_CHANCE_USED"));
    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
}

#[test]
fn a_freeze_revealed_during_flip_three_resolves_after_it_completes() {
    let deck = [Classic9, Classic3, ClassicFlipThree, ClassicFreeze, Classic6, Classic2];
    let state = start(&[A, B], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));

    let names = types(&outcome.events);
    let completed = names.iter().position(|name| name == "FORCED_DRAW_COMPLETED").unwrap();
    let required = names.iter().rposition(|name| name == "ACTION_TARGET_REQUIRED").unwrap();
    assert!(completed < required);

    let Some(Pending::Action(pending)) = &outcome.state.pending else {
        panic!("expected an action")
    };
    assert_eq!(pending.rule_id, ClassicFreeze);
    assert_eq!(pending.source_player_id, A);

    let frozen = act(&outcome.state, A, target(A));
    assert_eq!(status(&frozen.state, A), TurnStatus::Frozen);
}

#[test]
fn open_seven_during_flip_three_ends_the_round_immediately() {
    let deck = [
        Classic1,
        Classic2,
        Classic3,
        Classic4,
        Classic5,
        ClassicFlipThree,
        Classic6,
        Classic7,
        Classic8,
    ];
    let state = start(&[A, B], &deck).state;
    let mut state = act(&state, B, Command::Stay).state;
    for _ in 0..3 {
        state = act(&state, A, Command::Hit).state;
    }
    assert_eq!(tableau(&state, A), [Classic1, Classic3, Classic4, Classic5]);

    let state = act(&state, A, Command::Hit).state;
    let outcome = act(&state, A, target(A));

    assert!(has(&outcome.events, "OPEN_7_ACHIEVED"));
    assert!(!has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert!(has(&outcome.events, "ROUND_ENDED"));
    assert_eq!(round_scores(&outcome.events)[A], 49);
}

#[test]
fn a_flip_three_inside_a_flip_three_runs_both_sequences() {
    let deck = [
        Classic5,
        Classic3,
        ClassicFlipThree,
        ClassicFlipThree,
        Classic2,
        Classic7,
        Classic9,
        Classic8,
        Classic4,
    ];
    let state = start(&[A, B], &deck).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));
    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert!(matches!(outcome.state.pending, Some(Pending::Action(_))));

    let outcome = act(&outcome.state, A, target(B));
    assert_eq!(count(&outcome.events, "FORCED_DRAW_STARTED"), 1);
    assert_eq!(tableau(&outcome.state, B), [Classic3, Classic9, Classic8, Classic4]);
    assert!(outcome.state.pending.is_none());
    assert_eq!(outcome.state.current_player_id.as_deref(), Some(B));
}
