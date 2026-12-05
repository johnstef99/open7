use app::game::RuleId::{self, *};
use app::game::scoring::round_score;
use app::game::{
    CardId, Command, GameConfig, GameState, LobbyOptions, Mode, Open7Reward, Pending, Player, Snapshot, TurnStatus,
    legal_moves,
};

use crate::support::*;

fn vengeance(brutal: bool) -> GameConfig {
    GameConfig::from_options(&LobbyOptions {
        mode: Mode::Vengeance,
        brutal_mode: brutal,
        ..LobbyOptions::default()
    })
}

/// A Vengeance round in progress: players "0", "1", ... hold the given hands and player "0" is up.
fn vtable(hands: &[&[RuleId]], draws: &[RuleId], brutal: bool) -> GameState {
    let mut state = GameState::lobby("0", vengeance(brutal));
    state.players = (0..hands.len()).map(|seat| Player::new(seat.to_string())).collect();
    state.phase = app::game::Phase::WaitingForDecision;
    state.current_player_id = Some("0".into());
    state.round_number = 1;
    state.config_locked = true;

    let mut next: CardId = 0;
    for (seat, hand) in hands.iter().enumerate() {
        for &rule in *hand {
            state.cards.push(rule);
            state.players[seat].round.tableau.push(next);
            next += 1;
        }
    }
    for &rule in draws {
        state.cards.push(rule);
        state.draw_deck.push(next);
        next += 1;
    }

    state
}

fn hit(state: &GameState, player: &str) -> GameState {
    act(state, player, Command::Hit).state
}

fn pick(state: &GameState, player: &str, actor: &str) -> GameState {
    act(state, actor, target(player)).state
}

fn select(state: &GameState, card_id: CardId, actor: &str) -> GameState {
    act(state, actor, card(card_id)).state
}

fn score(state: &GameState, player: &str) -> i32 {
    round_score(state, state.player(player), 0)
}

fn final_score(state: &GameState, player: &str) -> i32 {
    state.round_scores[0].scores[player]
}

fn pending_action(state: &GameState) -> (RuleId, String) {
    match &state.pending {
        Some(Pending::Action(pending)) => (pending.rule_id, pending.source_player_id.clone()),
        other => panic!("expected a pending action, found {other:?}"),
    }
}

fn targets(state: &GameState, player: &str) -> Vec<String> {
    legal_moves(state, player)
        .pending_action
        .expect("pending action")
        .valid_target_ids
}

#[test]
fn deals_left_of_the_dealer_rotates_the_dealer_and_keeps_the_deck() {
    let deck = [Vengeance1, Vengeance2, Vengeance3, Vengeance4, Vengeance5, Vengeance6];
    let mut state = start_with(&["0", "1", "2"], &deck, vengeance(false)).state;
    assert_eq!(
        ["0", "1", "2"].map(|player| tableau(&state, player)),
        [vec![Vengeance3], vec![Vengeance1], vec![Vengeance2]]
    );

    for player in ["1", "2", "0"] {
        state = act(&state, player, Command::Stay).state;
    }
    let state = act(&state, "0", Command::StartNextRound).state;

    assert_eq!(state.dealer_player_id, "1");
    assert_eq!(
        ["0", "1", "2"].map(|player| tableau(&state, player)),
        [vec![Vengeance5], vec![Vengeance6], vec![Vengeance4]]
    );
    assert_eq!(state.discard_pile.len(), 3);
}

#[test]
fn ordinary_duplicate_sevens_and_thirteens_bust() {
    for rule in [Vengeance7, Vengeance13] {
        let state = hit(&vtable(&[&[rule], &[Vengeance2]], &[rule], false), "0");
        assert_eq!(status(&state, "0"), TurnStatus::Busted);
    }
}

#[test]
fn a_lucky_13_pair_is_allowed_in_either_order() {
    for (first, second) in [(Vengeance13, VengeanceLucky13), (VengeanceLucky13, Vengeance13)] {
        let mut state = vtable(&[&[first], &[Vengeance2]], &[second, Vengeance13], false);
        set_status(&mut state, "1", TurnStatus::Stayed);

        let state = hit(&state, "0");
        assert_eq!(score(&state, "0"), 26);

        let state = hit(&state, "0");
        assert_eq!(status(&state, "0"), TurnStatus::Busted);
    }
}

#[test]
fn unlucky_seven_clears_the_hand_and_a_later_seven_busts() {
    let state = vtable(
        &[&[Vengeance7, Vengeance10, VengeanceMinus2], &[]],
        &[VengeanceUnlucky7, Vengeance7],
        false,
    );
    let state = hit(&state, "0");
    assert_eq!(tableau(&state, "0"), [VengeanceUnlucky7]);

    let state = act(&state, "1", Command::Stay).state;
    let state = hit(&state, "0");
    assert_eq!(status(&state, "0"), TurnStatus::Busted);
}

#[test]
fn the_zero_forces_hits_and_scores_nothing_until_open_seven() {
    let hand = [
        VengeanceZero,
        Vengeance1,
        Vengeance2,
        Vengeance3,
        Vengeance4,
        Vengeance5,
    ];
    let state = vtable(&[&hand, &[]], &[Vengeance6], false);
    assert!(!legal_moves(&state, "0").can_stay);
    assert_eq!(score(&state, "0"), 0);

    let state = hit(&state, "0");
    assert_eq!(final_score(&state, "0"), 36);
}

#[test]
fn divides_before_subtracting_and_only_brutal_goes_negative() {
    for brutal in [false, true] {
        let state = vtable(&[&[Vengeance13, VengeanceDiv2, VengeanceMinus10], &[]], &[], brutal);
        assert_eq!(score(&state, "0"), if brutal { -4 } else { 0 });
    }

    let state = vtable(&[&[VengeanceMinus6], &[]], &[], true);
    assert_eq!(score(&state, "0"), -6);
}

#[test]
fn the_drawer_can_assign_a_modifier_to_a_stayed_player() {
    let mut state = vtable(&[&[Vengeance1], &[Vengeance13]], &[VengeanceMinus6], false);
    set_status(&mut state, "1", TurnStatus::Stayed);

    let state = hit(&state, "0");
    assert_eq!(targets(&state, "0"), ["0", "1"]);

    let state = pick(&state, "1", "0");
    assert_eq!(tableau(&state, "0"), [Vengeance1]);
    assert_eq!(score(&state, "1"), 7);
    assert_eq!(state.current_player_id.as_deref(), Some("0"));
}

#[test]
fn only_brutal_allows_modifiers_on_busted_players() {
    for brutal in [false, true] {
        let state = vtable(
            &[&[Vengeance6], &[Vengeance5]],
            &[Vengeance6, VengeanceMinus4, VengeanceDiscard],
            brutal,
        );
        let state = hit(&state, "0");
        let state = hit(&state, "1");
        assert_eq!(targets(&state, "1"), if brutal { vec!["0", "1"] } else { vec!["1"] });

        if !brutal {
            assert!(rejection(&state, "1", target("0")).contains("not valid"));
            continue;
        }

        let state = pick(&state, "0", "1");
        assert_eq!(score(&state, "0"), -4);

        let state = hit(&state, "1");
        assert_eq!(targets(&state, "1"), ["1"]);
        let state = select(&state, card_of(&state, "1", Vengeance5), "1");
        let state = act(&state, "1", Command::Stay).state;
        assert_eq!(final_score(&state, "0"), -4);
    }
}

#[test]
fn the_brutal_open7_penalty_reaches_a_busted_opponent() {
    let hand = [Vengeance1, Vengeance2, Vengeance3, Vengeance4, Vengeance5, Vengeance7];
    let state = vtable(&[&[Vengeance6], &hand], &[Vengeance6, Vengeance8], true);
    let state = hit(&state, "0");
    let state = hit(&state, "1");
    let reward = Command::SelectOpen7Reward {
        choice: Open7Reward::Minus15,
        target_player_id: Some("0".into()),
    };
    let state = act(&state, "1", reward).state;

    assert_eq!(
        state.round_scores[0].scores,
        [("0".into(), -15), ("1".into(), 30)].into()
    );
}

#[test]
fn just_one_more_can_target_yourself_with_the_zero_and_forces_a_stay() {
    let mut state = vtable(
        &[&[VengeanceZero], &[Vengeance2]],
        &[VengeanceJustOneMore, Vengeance3],
        false,
    );
    set_status(&mut state, "1", TurnStatus::Busted);

    let state = hit(&state, "0");
    assert_eq!(targets(&state, "0"), ["0"]);

    let state = pick(&state, "0", "0");
    assert_eq!(status(&state, "0"), TurnStatus::Stayed);
    assert_eq!(final_score(&state, "0"), 0);
}

#[test]
fn an_action_drawn_by_just_one_more_resolves_before_the_round_ends() {
    let draws = [
        VengeanceJustOneMore,
        VengeanceFlipFour,
        Vengeance2,
        Vengeance3,
        Vengeance4,
        Vengeance5,
    ];
    let mut state = vtable(&[&[Vengeance1], &[]], &draws, false);
    set_status(&mut state, "1", TurnStatus::Busted);

    let state = pick(&hit(&state, "0"), "0", "0");
    assert_eq!(pending_action(&state), (VengeanceFlipFour, "0".into()));

    let state = pick(&state, "0", "0");
    assert_eq!(status(&state, "0"), TurnStatus::Stayed);
    assert_eq!(final_score(&state, "0"), 15);
}

#[test]
fn flip_four_defers_actions_and_modifiers_in_order() {
    let draws = [
        VengeanceFlipFour,
        VengeanceMinus4,
        VengeanceDiscard,
        Vengeance3,
        Vengeance5,
        Vengeance6,
    ];
    let state = vtable(&[&[Vengeance1], &[Vengeance2]], &draws, false);
    let state = pick(&hit(&state, "0"), "1", "0");

    assert_eq!(tableau(&state, "1"), [Vengeance2, Vengeance3, Vengeance5]);
    assert_eq!(pending_action(&state), (VengeanceMinus4, "1".into()));
    assert_eq!(state.draw_deck.len(), 1);

    let state = pick(&state, "0", "1");
    assert_eq!(pending_action(&state), (VengeanceDiscard, "1".into()));

    let state = select(&state, card_of(&state, "0", VengeanceMinus4), "1");
    assert!(state.pending.is_none());
    assert_eq!(state.current_player_id.as_deref(), Some("1"));
}

#[test]
fn flip_four_discards_deferred_cards_when_its_recipient_busts() {
    let draws = [
        VengeanceFlipFour,
        VengeanceMinus4,
        VengeanceDiscard,
        Vengeance2,
        Vengeance5,
    ];
    let state = vtable(&[&[Vengeance1], &[Vengeance2]], &draws, false);
    let state = pick(&hit(&state, "0"), "1", "0");

    assert_eq!(status(&state, "1"), TurnStatus::Busted);
    assert!(state.pending.is_none());
    assert!(state.resolution_zone.is_empty());
    assert!(state.discard_pile.iter().any(|&id| state.rule(id) == VengeanceMinus4));
    assert_eq!(state.draw_deck.len(), 1);
}

#[test]
fn unlucky_seven_during_flip_four_clears_and_the_flips_continue() {
    let draws = [VengeanceFlipFour, Vengeance3, VengeanceUnlucky7, Vengeance4, Vengeance5];
    let state = vtable(&[&[Vengeance1], &[Vengeance2, VengeanceMinus2]], &draws, false);
    let state = pick(&hit(&state, "0"), "1", "0");

    assert_eq!(tableau(&state, "1"), [VengeanceUnlucky7, Vengeance4, Vengeance5]);
}

#[test]
fn open_seven_ends_flip_four_and_cancels_pending_effects() {
    let hand = [Vengeance2, Vengeance3, Vengeance4, Vengeance5, Vengeance6, Vengeance7];
    let draws = [VengeanceFlipFour, VengeanceMinus10, Vengeance8, Vengeance9, Vengeance10];
    let state = vtable(&[&[Vengeance1], &hand], &draws, false);
    let state = pick(&hit(&state, "0"), "1", "0");

    assert_eq!(final_score(&state, "1"), 50);
    assert!(state.resolution_queue.is_empty());
    assert!(state.resolution_zone.is_empty());
    assert_eq!(state.draw_deck.len(), 2);
}

#[test]
fn nested_forced_effects_resume_the_original_turn() {
    let draws = [
        VengeanceFlipFour,
        VengeanceJustOneMore,
        Vengeance4,
        Vengeance5,
        Vengeance6,
        Vengeance7,
    ];
    let mut state = vtable(&[&[Vengeance1], &[Vengeance2], &[Vengeance3]], &draws, false);
    set_status(&mut state, "1", TurnStatus::Stayed);

    let state = pick(&hit(&state, "0"), "1", "0");
    let state = pick(&state, "2", "1");

    assert_eq!(status(&state, "1"), TurnStatus::Stayed);
    assert_eq!(status(&state, "2"), TurnStatus::Stayed);
    assert_eq!(state.current_player_id.as_deref(), Some("0"));
}

#[test]
fn card_actions_without_targets_on_the_deal_are_discarded() {
    for rule in [VengeanceSteal, VengeanceSwap, VengeanceDiscard] {
        let state = start_with(&["0", "1"], &[rule, Vengeance1], vengeance(false)).state;
        assert!(state.pending.is_none());
        assert_eq!(
            state.discard_pile.iter().map(|&id| state.rule(id)).collect::<Vec<_>>(),
            [rule]
        );
    }
}

#[test]
fn stealing_a_duplicate_busts_the_thief() {
    let state = vtable(&[&[Vengeance8], &[Vengeance8]], &[VengeanceSteal], false);
    let state = select(&hit(&state, "0"), card_of(&state, "1", Vengeance8), "0");
    assert_eq!(status(&state, "0"), TurnStatus::Busted);
}

#[test]
fn stealing_unlucky_seven_clears_the_thiefs_hand() {
    let state = vtable(
        &[&[Vengeance8, VengeanceMinus4], &[VengeanceUnlucky7]],
        &[VengeanceSteal],
        false,
    );
    let state = select(&hit(&state, "0"), card_of(&state, "1", VengeanceUnlucky7), "0");
    assert_eq!(tableau(&state, "0"), [VengeanceUnlucky7]);
}

#[test]
fn swapping_between_two_other_players_can_bust_the_receiver() {
    let state = vtable(
        &[&[], &[Vengeance8, Vengeance2], &[Vengeance8, Vengeance3]],
        &[VengeanceSwap],
        false,
    );
    let state = hit(&state, "0");

    let everything: Vec<CardId> = state
        .players
        .iter()
        .flat_map(|player| player.round.tableau.clone())
        .collect();
    let snapshot = serde_json::to_value(Snapshot::of(&state, false)).unwrap();
    assert_eq!(
        snapshot["pendingInteraction"]["validCardIds"],
        serde_json::json!(everything)
    );

    let state = select(&state, card_of(&state, "1", Vengeance2), "0");
    assert!(rejection(&state, "0", card(card_of(&state, "1", Vengeance8))).contains("not a valid target"));

    let state = select(&state, card_of(&state, "2", Vengeance8), "0");
    assert_eq!(status(&state, "1"), TurnStatus::Busted);
    assert_eq!(tableau(&state, "2"), [Vengeance3, Vengeance2]);
}

#[test]
fn swapping_the_zero_transfers_the_hit_restriction() {
    let mut state = vtable(&[&[Vengeance8], &[VengeanceZero]], &[VengeanceSwap], false);
    set_status(&mut state, "1", TurnStatus::Stayed);

    let state = select(&hit(&state, "0"), card_of(&state, "0", Vengeance8), "0");
    let state = select(&state, card_of(&state, "1", VengeanceZero), "0");

    assert!(!legal_moves(&state, "0").can_stay);
    assert_eq!(status(&state, "1"), TurnStatus::Stayed);
}

#[test]
fn deferred_actions_without_targets_are_skipped() {
    let draws = [
        VengeanceFlipFour,
        VengeanceSwap,
        VengeanceSwap,
        VengeanceDiscard,
        VengeanceSteal,
        Vengeance8,
    ];
    let state = vtable(&[&[], &[]], &draws, false);
    let state = pick(&hit(&state, "0"), "0", "0");

    assert!(state.pending.is_none());
    assert!(state.resolution_zone.is_empty());
    assert_eq!(state.current_player_id.as_deref(), Some("1"));
}

#[test]
fn a_stayed_player_can_open_seven_by_receiving_a_swapped_number() {
    let hand = [
        Vengeance1,
        Vengeance2,
        Vengeance3,
        Vengeance4,
        Vengeance5,
        Vengeance6,
        VengeanceMinus4,
    ];
    let mut state = vtable(&[&[Vengeance8], &hand], &[VengeanceSwap], false);
    set_status(&mut state, "1", TurnStatus::Stayed);

    let state = select(&hit(&state, "0"), card_of(&state, "0", Vengeance8), "0");
    let state = select(&state, card_of(&state, "1", VengeanceMinus4), "0");

    assert_eq!(status(&state, "1"), TurnStatus::Open7);
    assert_eq!(final_score(&state, "1"), 44);
}

#[test]
fn stealing_lucky_13_allows_a_second_13_and_completes_open_seven() {
    let hand = [Vengeance13, Vengeance1, Vengeance2, Vengeance3, Vengeance4, Vengeance5];
    let state = vtable(&[&hand, &[VengeanceLucky13]], &[VengeanceSteal], false);
    let state = select(&hit(&state, "0"), card_of(&state, "1", VengeanceLucky13), "0");

    assert_eq!(final_score(&state, "0"), 56);
}

#[test]
fn reshuffles_discards_mid_round_without_touching_busted_cards() {
    let state = vtable(&[&[Vengeance8], &[Vengeance2]], &[Vengeance8, Vengeance3], false);
    let mut state = hit(&state, "0");
    let discarded = state.draw_deck.pop().unwrap();
    state.discard_pile.push(discarded);

    let state = hit(&state, "1");
    assert_eq!(tableau(&state, "0"), [Vengeance8, Vengeance8]);
    assert_eq!(tableau(&state, "1"), [Vengeance2, Vengeance3]);
    assert!(state.discard_pile.is_empty());
}
