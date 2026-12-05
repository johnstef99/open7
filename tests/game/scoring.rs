use app::game::RuleId::*;
use app::game::scoring::{
    can_stay, has_the_zero, held_second_chances, open7_progress, round_score, straight_card_ids, would_bust_from_number,
};
use app::game::{Mode, TurnStatus};

use crate::support::*;

const SELECTOR_CARDS: [app::game::RuleId; 10] = [
    Classic8,
    ClassicX2,
    ClassicSecondChance,
    VengeanceZero,
    VengeanceLucky13,
    VengeanceMinus10,
    ClassicPlus6,
    VengeanceLucky13,
    Classic7,
    VengeanceUnlucky7,
];

#[test]
fn the_zero_and_staying_are_derived_from_the_tableau() {
    let mut state = table(&[A, B], Mode::Mixed, &SELECTOR_CARDS);
    assert!(!has_the_zero(&state, state.player(A)));
    assert!(can_stay(&state, state.player(A)));

    give(&mut state, A, 3);
    assert!(has_the_zero(&state, state.player(A)));
    assert!(!can_stay(&state, state.player(A)));

    give(&mut state, B, 3);
    assert!(can_stay(&state, state.player(A)));
    assert!(!can_stay(&state, state.player(B)));
}

#[test]
fn counts_second_chances_and_open7_progress() {
    let mut state = table(&[A, B], Mode::Mixed, &SELECTOR_CARDS);
    give_all(&mut state, A, &[0, 4, 5, 2]);

    assert_eq!(held_second_chances(&state, state.player(A)), 1);
    assert_eq!(open7_progress(&state, state.player(A)), 2);
}

#[test]
fn duplicates_bust_across_decks_but_two_lucky_13s_are_allowed() {
    let mut state = table(&[A, B], Mode::Mixed, &SELECTOR_CARDS);
    give(&mut state, A, 0);
    assert!(would_bust_from_number(&state, state.player(A), Vengeance8));
    assert!(!would_bust_from_number(&state, state.player(A), Classic9));

    give(&mut state, B, 4);
    assert!(!would_bust_from_number(&state, state.player(B), VengeanceLucky13));
    give(&mut state, B, 7);
    assert_eq!(open7_progress(&state, state.player(B)), 2);
    assert!(would_bust_from_number(&state, state.player(B), VengeanceLucky13));
}

#[test]
fn a_second_seven_conflicts_with_a_retained_unlucky_seven() {
    let mut state = table(&[A, B], Mode::Mixed, &SELECTOR_CARDS);
    give(&mut state, A, 9);
    assert!(would_bust_from_number(&state, state.player(A), Classic7));
}

#[test]
fn identifies_every_card_in_a_long_straight() {
    let mut state = table(
        &[A],
        Mode::Classic,
        &[
            Classic1,
            Classic2,
            Classic3,
            Classic4,
            Classic5,
            Classic6,
            Classic9,
            ClassicPlus6,
        ],
    );
    give_all(&mut state, A, &[0, 1, 2, 3, 4, 5, 6, 7]);

    assert_eq!(
        straight_card_ids(&state, state.player(A))
            .into_iter()
            .collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
}

fn scored(mode: Mode, cards: &[app::game::RuleId], adjust: impl FnOnce(&mut app::game::GameState)) -> i32 {
    let mut state = table(&[A], mode, cards);
    give_all(&mut state, A, &(0..cards.len() as u32).collect::<Vec<_>>());
    adjust(&mut state);
    round_score(&state, state.player(A), 0)
}

#[test]
fn scoring_follows_numbers_multiply_divide_then_additives() {
    assert_eq!(
        scored(
            Mode::Mixed,
            &[Classic12, Classic9, Classic5, Classic3, ClassicX2, ClassicPlus6],
            |_| {}
        ),
        64
    );
    assert_eq!(
        scored(
            Mode::Mixed,
            &[
                Classic12,
                Classic9,
                Classic5,
                Classic3,
                ClassicX2,
                VengeanceDiv2,
                ClassicPlus8,
                VengeanceMinus10
            ],
            |_| {}
        ),
        27
    );
    assert_eq!(scored(Mode::Mixed, &[Classic11, VengeanceDiv2], |_| {}), 5);
}

#[test]
fn multiply_does_not_apply_to_the_open7_bonus() {
    let mut state = table(
        &[A],
        Mode::Mixed,
        &[Classic12, Classic9, Classic5, Classic3, ClassicX2, ClassicPlus6],
    );
    give_all(&mut state, A, &[0, 1, 2, 3, 4, 5]);
    assert_eq!(round_score(&state, state.player(A), 15), 79);
}

#[test]
fn straight_mode_adds_ten_for_five_consecutive_numbers() {
    let straight = |state: &mut app::game::GameState| state.config.variant_rules.straight_bonus = true;

    assert_eq!(
        scored(
            Mode::Classic,
            &[Classic1, Classic2, Classic3, Classic4, Classic5, ClassicPlus6],
            straight
        ),
        31
    );
    assert_eq!(
        scored(
            Mode::Classic,
            &[Classic1, Classic2, Classic3, Classic5, Classic6],
            straight
        ),
        17
    );
    assert_eq!(
        scored(
            Mode::Classic,
            &[Classic1, Classic2, Classic3, Classic4, Classic5],
            |state| {
                straight(state);
                set_status(state, A, TurnStatus::Busted);
            }
        ),
        0
    );
}

#[test]
fn modifiers_alone_score_nothing() {
    let frozen = |state: &mut app::game::GameState| set_status(state, A, TurnStatus::Frozen);

    assert_eq!(
        scored(
            Mode::Classic,
            &[ClassicPlus10, ClassicPlus2, ClassicPlus6, ClassicPlus4],
            frozen
        ),
        0
    );
    assert_eq!(scored(Mode::Classic, &[ClassicPlus10, Classic5], frozen), 15);
}

#[test]
fn negative_scores_clamp_unless_allowed() {
    assert_eq!(scored(Mode::Mixed, &[VengeanceMinus10], |_| {}), 0);
    assert_eq!(
        scored(Mode::Mixed, &[Classic5, VengeanceMinus10], |state| {
            state.config.variant_rules.allow_negative_scores = true;
        }),
        -5
    );
}

#[test]
fn busted_players_score_zero() {
    assert_eq!(
        scored(Mode::Mixed, &[Classic12, Classic9, ClassicPlus6], |state| set_status(
            state,
            A,
            TurnStatus::Busted
        )),
        0
    );
}

#[test]
fn invariants_catch_misplaced_cards_and_second_chance_hoarding() {
    let mut state = table(
        &[A, B],
        Mode::Classic,
        &[Classic8, ClassicSecondChance, ClassicSecondChance],
    );
    assert!(invariant_errors(&state).is_empty());

    state.discard_pile.push(0);
    assert!(
        invariant_errors(&state)
            .iter()
            .any(|error| error.contains("both DRAW_DECK and DISCARD_PILE"))
    );

    let mut state = table(&[A, B], Mode::Classic, &[ClassicSecondChance, ClassicSecondChance]);
    give_all(&mut state, A, &[0, 1]);
    assert!(
        invariant_errors(&state)
            .iter()
            .any(|error| error.contains("Second Chance"))
    );

    let mut state = table(&[A], Mode::Classic, &[]);
    set_status(&mut state, A, TurnStatus::Busted);
    assert!(
        invariant_errors(&state)
            .iter()
            .any(|error| error.contains("expected PLAYING"))
    );
}
