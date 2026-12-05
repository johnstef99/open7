use app::game::RuleId::*;
use app::game::scoring::can_stay;
use app::game::{Command, GameConfig, Mode, Pending, TurnStatus};

use crate::support::*;

fn mixed() -> GameConfig {
    config(Mode::Mixed)
}

#[test]
fn duplicates_bust_across_deck_boundaries() {
    let state = start_with(&[A, B], &[Classic8, Vengeance2, Vengeance8, Classic1], mixed()).state;
    let state = act(&state, B, Command::Stay).state;
    assert!(has(&act(&state, A, Command::Hit).events, "PLAYER_BUSTED"));
}

#[test]
fn classic_second_chance_protects_against_a_vengeance_duplicate() {
    let deck = [ClassicSecondChance, Vengeance2, Vengeance9, Vengeance9, Classic1];
    let state = start_with(&[A, B], &deck, mixed()).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Hit).state;
    let outcome = act(&state, A, Command::Hit);

    assert!(has(&outcome.events, "SECOND_CHANCE_USED"));
    assert_eq!(tableau(&outcome.state, A), [Vengeance9]);
}

#[test]
fn steal_moves_a_classic_card() {
    let state = start_with(&[A, B], &[ClassicX2, Vengeance8, VengeanceSteal], mixed()).state;
    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, B, card(card_of(&state, A, ClassicX2))).state;

    assert_eq!(tableau(&state, B), [Vengeance8, ClassicX2]);
    assert!(tableau(&state, A).is_empty());
}

#[test]
fn swap_exchanges_cards_across_decks() {
    let state = start_with(&[A, B], &[ClassicPlus6, Vengeance8, VengeanceSwap], mixed()).state;
    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, B, card(card_of(&state, B, Vengeance8))).state;
    let outcome = act(&state, B, card(card_of(&state, A, ClassicPlus6)));

    assert!(has(&outcome.events, "CARD_SWAPPED"));
    assert_eq!(tableau(&outcome.state, B), [ClassicPlus6]);
    assert_eq!(tableau(&outcome.state, A), [Vengeance8]);
}

#[test]
fn discard_removes_a_classic_modifier() {
    let state = start_with(&[A, B], &[ClassicX2, Vengeance8, VengeanceDiscard], mixed()).state;
    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, B, target(A)).state;
    let state = act(&state, B, card(card_of(&state, A, ClassicX2))).state;

    assert!(tableau(&state, A).is_empty());
    assert!(state.discard_pile.iter().any(|&id| state.rule(id) == ClassicX2));
}

#[test]
fn stealing_the_zero_transfers_its_stay_restriction() {
    let state = start_with(&[A, B], &[VengeanceZero, Vengeance8, VengeanceSteal], mixed()).state;
    assert!(!can_stay(&state, state.player(A)));
    assert!(can_stay(&state, state.player(B)));

    let state = act(&state, B, Command::Hit).state;
    let state = act(&state, B, card(card_of(&state, A, VengeanceZero))).state;

    assert!(can_stay(&state, state.player(A)));
    assert!(!can_stay(&state, state.player(B)));
}

#[test]
fn classic_freeze_only_offers_playing_players() {
    let state = start_with(&[A, B, C], &[Classic9, Vengeance2, Classic4, ClassicFreeze], mixed()).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, C, Command::Hit).state;

    let Some(Pending::Action(pending)) = &state.pending else {
        panic!("expected an action")
    };
    assert_eq!(pending.rule_id, ClassicFreeze);
    assert_eq!(pending.valid_target_ids, [A, C]);

    let state = act(&state, C, target(A)).state;
    assert_eq!(status(&state, A), TurnStatus::Frozen);
}

#[test]
fn just_one_more_excludes_the_actor_and_hits_stayed_players() {
    let state = start_with(
        &[A, B],
        &[Classic9, Vengeance2, VengeanceJustOneMore, Classic5],
        mixed(),
    )
    .state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Hit).state;

    let Some(Pending::Action(pending)) = &state.pending else {
        panic!("expected an action")
    };
    assert_eq!(pending.valid_target_ids, [B]);

    let outcome = act(&state, A, target(B));
    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert_eq!(status(&outcome.state, B), TurnStatus::Stayed);
    assert_eq!(tableau(&outcome.state, B), [Vengeance2, Classic5]);
}

#[test]
fn flip_three_can_reveal_vengeance_cards() {
    let deck = [
        Classic9,
        Classic3,
        ClassicFlipThree,
        VengeanceMinus4,
        VengeanceLucky13,
        Classic2,
    ];
    let state = start_with(&[A, B], &deck, mixed()).state;
    let state = act(&state, B, Command::Hit).state;
    let outcome = act(&state, B, target(A));

    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert_eq!(
        tableau(&outcome.state, A),
        [Classic9, VengeanceMinus4, VengeanceLucky13, Classic2]
    );
}

#[test]
fn flip_four_can_reveal_classic_cards() {
    let deck = [
        Classic9,
        Vengeance2,
        VengeanceFlipFour,
        ClassicX2,
        Classic5,
        Classic6,
        Classic7,
    ];
    let state = start_with(&[A, B], &deck, mixed()).state;
    let state = act(&state, B, Command::Stay).state;
    let state = act(&state, A, Command::Hit).state;
    let outcome = act(&state, A, target(B));

    assert!(has(&outcome.events, "FORCED_DRAW_COMPLETED"));
    assert_eq!(
        tableau(&outcome.state, B),
        [Vengeance2, ClassicX2, Classic5, Classic6, Classic7]
    );
}

#[test]
fn without_the_open7_penalty_open_seven_scores_an_automatic_bonus() {
    let deck = [
        Classic6, Classic2, Classic10, Classic11, Classic12, Classic9, Classic8, Classic7,
    ];
    let mut state = start_with(&[A, B], &deck, mixed()).state;
    state = act(&state, B, Command::Stay).state;

    for _ in 0..6 {
        let outcome = act(&state, A, Command::Hit);
        state = outcome.state;
        if has(&outcome.events, "OPEN_7_ACHIEVED") {
            break;
        }
    }

    assert_eq!(state.player(A).total_score, 63 + 15);
    assert!(!matches!(state.pending, Some(Pending::Open7Reward { .. })));
}
