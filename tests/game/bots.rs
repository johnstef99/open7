use app::game::RuleId::{self, *};
use app::game::bots::{awaited_input, choose_bot_command, timeout_command};
use app::game::rng::{Rng, SeededRng};
use app::game::{
    CardId, Command, Engine, GameConfig, GameState, Mode, Open7Reward, Pending, Phase, Player, VariantRules,
};

use crate::support::*;

struct Fixed(usize);

impl Rng for Fixed {
    fn next_int(&mut self, bound: usize) -> usize {
        self.0.min(bound - 1)
    }
}

fn decision(held: &[RuleId], remaining: &[RuleId]) -> GameState {
    let mut state = GameState::lobby("human", config(Mode::Classic));
    state.players.insert(0, Player::new("bot"));
    state.phase = Phase::WaitingForDecision;
    state.current_player_id = Some("bot".into());
    state.cards = [held, remaining].concat();
    state.players[0].round.tableau = (0..held.len() as CardId).collect();
    state.draw_deck = (held.len() as CardId..state.cards.len() as CardId).collect();
    state
}

fn choose(state: &mut GameState, roll: usize) -> Option<Command> {
    choose_bot_command(state, "bot", &mut Fixed(roll))
}

#[test]
fn accepts_65_percent_safety_on_30_percent_of_decisions() {
    let remaining = [vec![Classic10; 7], vec![Classic1; 13]].concat();
    let mut state = decision(&[Classic10], &remaining);
    state.players[0].round.bot_chasing_open7 = Some(false);

    let commands: Vec<Command> = (0..100).map(|roll| choose(&mut state, roll).unwrap()).collect();
    assert_eq!(commands.iter().filter(|command| **command == Command::Stay).count(), 70);
    assert_eq!(commands.iter().filter(|command| **command == Command::Hit).count(), 30);

    state.draw_deck.pop();
    assert_eq!(choose(&mut state, 0), Some(Command::Stay));
}

#[test]
fn takes_safe_draws_respects_second_chance_and_avoids_certain_busts() {
    let cases: [(&[RuleId], &[RuleId], Command); 4] = [
        (&[Classic10], &[Classic1], Command::Hit),
        (&[Classic10, ClassicSecondChance], &[Classic10], Command::Hit),
        (&[Classic10], &[Classic10], Command::Stay),
        (&[VengeanceZero], &[Classic1], Command::Hit),
    ];

    for (held, remaining, expected) in cases {
        let mut state = decision(held, remaining);
        assert_eq!(
            choose_bot_command(&mut state, "bot", &mut SeededRng::new(5)),
            Some(expected)
        );
    }
}

#[test]
fn banks_a_winning_score() {
    let mut state = decision(&[Classic10], &[Classic1]);
    state.players[0].total_score = 190;
    state.players[0].round.bot_chasing_open7 = Some(false);
    assert_eq!(choose(&mut state, 0), Some(Command::Stay));
}

#[test]
fn chases_open_seven_in_ten_percent_of_rounds_and_keeps_that_choice() {
    let mut hits = 0;
    for roll in 0..100 {
        let mut state = decision(&[Classic10], &[Classic10, Classic1]);
        let command = choose(&mut state, roll);
        assert_eq!(state.players[0].round.bot_chasing_open7, Some(roll < 10));
        assert_eq!(choose(&mut state, 99), command);
        hits += usize::from(command == Some(Command::Hit));
    }
    assert_eq!(hits, 10);
}

#[test]
fn claims_its_reward_and_never_forces_draws_on_itself() {
    let mut state = decision(&[Classic10], &[Classic1]);
    state.pending = Some(Pending::Open7Reward {
        player_id: "bot".into(),
    });
    assert_eq!(
        choose(&mut state, 1),
        Some(Command::SelectOpen7Reward {
            choice: Open7Reward::Plus15,
            target_player_id: None
        })
    );

    state.pending = Some(Pending::Action(app::game::state::PendingAction {
        source_card_id: 0,
        source_player_id: "bot".into(),
        rule_id: ClassicFlipThree,
        valid_target_ids: vec!["bot".into(), "human".into()],
        chosen_target_player_id: None,
        chosen_actor_card_id: None,
    }));
    assert_eq!(choose(&mut state, 1), Some(target("human")));
}

#[test]
fn timeouts_stay_when_allowed_and_hit_otherwise() {
    let state = decision(&[Classic10], &[Classic1]);
    assert_eq!(timeout_command(&state), Some(("bot".into(), Command::Stay)));

    let state = decision(&[VengeanceZero], &[Classic1]);
    assert_eq!(timeout_command(&state), Some(("bot".into(), Command::Hit)));
}

/// Plays whole bot-only games across every mode and variant, checking invariants after every move.
#[test]
fn bots_complete_games_in_every_mode_without_getting_stuck() {
    for mode in [Mode::Classic, Mode::Vengeance, Mode::Mixed] {
        let seeds = if mode == Mode::Vengeance { 40 } else { 12 };
        for seed in 1..=seeds {
            let mut cfg = GameConfig::new(mode);
            cfg.target_score = 50;
            if seed % 2 == 0 {
                cfg.variant_rules = match mode {
                    Mode::Classic => VariantRules {
                        straight_bonus: true,
                        ..VariantRules::default()
                    },
                    Mode::Vengeance => VariantRules::brutal(),
                    Mode::Mixed => VariantRules {
                        allow_negative_scores: true,
                        open7_penalty: true,
                        ..VariantRules::default()
                    },
                };
            }

            play_bot_game(cfg, seed);
        }
    }
}

fn play_bot_game(cfg: GameConfig, seed: u32) {
    let mut engine = Engine::new(SeededRng::new(seed));
    let mut bot_rng = SeededRng::new(seed.wrapping_mul(7919));
    let mut state = lobby(&["one", "two", "three"], cfg);
    state = engine.dispatch(&state, "one", Command::StartGame).unwrap().state;

    for _ in 0..3000 {
        if state.phase == Phase::GameOver {
            return;
        }

        let (player, command) = if state.phase == Phase::RoundScoring && state.pending.is_none() {
            ("one".to_owned(), Command::StartNextRound)
        } else {
            let input = awaited_input(&state).unwrap_or_else(|| panic!("seed {seed} stuck in {:?}", state.phase));
            let command = choose_bot_command(&mut state, &input.player_id, &mut bot_rng)
                .unwrap_or_else(|| panic!("seed {seed}: bot had no move in {:?}", state.pending));
            (input.player_id, command)
        };

        state = engine
            .dispatch(&state, &player, command.clone())
            .unwrap_or_else(|error| panic!("seed {seed}: {command:?} rejected: {error}"))
            .state;
        assert_invariants(&state);
    }

    panic!("seed {seed} did not finish (round {})", state.round_number);
}
