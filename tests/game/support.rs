use std::collections::BTreeMap;

use app::game::rng::SeededRng;
use app::game::scoring::held_second_chances;
use app::game::{
    CardId, Command, Engine, GameConfig, GameEvent, GameState, IllegalCommand, Mode, Outcome, Phase, Player, RuleId,
    TurnStatus,
};

pub const A: &str = "alice";
pub const B: &str = "bob";
pub const C: &str = "carol";

pub fn config(mode: Mode) -> GameConfig {
    GameConfig::new(mode)
}

pub fn lobby(players: &[&str], config: GameConfig) -> GameState {
    let mut state = GameState::lobby(players[0], config);
    state.players.extend(players[1..].iter().map(|&id| Player::new(id)));
    state
}

pub fn start(players: &[&str], deck: &[RuleId]) -> Outcome {
    start_with(players, deck, config(Mode::Classic))
}

pub fn start_with(players: &[&str], deck: &[RuleId], config: GameConfig) -> Outcome {
    let state = lobby(players, config);
    let outcome = engine(Some(deck))
        .dispatch(&state, players[0], Command::StartGame)
        .expect("game starts");
    assert_invariants(&outcome.state);
    outcome
}

pub fn act(state: &GameState, player_id: &str, command: Command) -> Outcome {
    try_act(state, player_id, command).unwrap_or_else(|error| panic!("illegal command: {error}"))
}

pub fn act_with_deck(state: &GameState, player_id: &str, command: Command, deck: &[RuleId]) -> Outcome {
    let outcome = engine(Some(deck))
        .dispatch(state, player_id, command)
        .expect("command is legal");
    assert_invariants(&outcome.state);
    outcome
}

pub fn try_act(state: &GameState, player_id: &str, command: Command) -> Result<Outcome, IllegalCommand> {
    let outcome = engine(None).dispatch(state, player_id, command)?;
    assert_invariants(&outcome.state);
    Ok(outcome)
}

pub fn rejection(state: &GameState, player_id: &str, command: Command) -> String {
    match try_act(state, player_id, command) {
        Ok(_) => panic!("command was accepted"),
        Err(error) => error.0,
    }
}

pub fn target(player_id: &str) -> Command {
    Command::SelectPlayerTarget {
        target_player_id: player_id.to_owned(),
    }
}

pub fn card(card_id: CardId) -> Command {
    Command::SelectCardTarget { card_id }
}

pub fn tableau(state: &GameState, player_id: &str) -> Vec<RuleId> {
    state
        .player(player_id)
        .round
        .tableau
        .iter()
        .map(|&id| state.rule(id))
        .collect()
}

pub fn card_of(state: &GameState, player_id: &str, rule: RuleId) -> CardId {
    *state
        .player(player_id)
        .round
        .tableau
        .iter()
        .find(|&&id| state.rule(id) == rule)
        .unwrap_or_else(|| panic!("{player_id} does not hold {rule:?}"))
}

pub fn status(state: &GameState, player_id: &str) -> TurnStatus {
    state.player(player_id).status()
}

pub fn set_status(state: &mut GameState, player_id: &str, status: TurnStatus) {
    state.player_mut(player_id).round.turn_status = status;
}

pub fn types(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| {
            serde_json::to_value(event).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

pub fn has(events: &[GameEvent], kind: &str) -> bool {
    types(events).iter().any(|name| name == kind)
}

pub fn count(events: &[GameEvent], kind: &str) -> usize {
    types(events).iter().filter(|name| *name == kind).count()
}

pub fn round_scores(events: &[GameEvent]) -> BTreeMap<String, i32> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::RoundScoreApplied {
                player_id, round_score, ..
            } => Some((player_id.clone(), *round_score)),
            _ => None,
        })
        .collect()
}

pub fn is_dealing_or_deciding(state: &GameState) -> bool {
    matches!(state.phase, Phase::InitialDeal | Phase::WaitingForDecision)
}

/// Every card lives in exactly one place, nobody holds two Second Chances, and the current player can act.
pub fn invariant_errors(state: &GameState) -> Vec<String> {
    let mut errors = Vec::new();
    let mut seen: BTreeMap<CardId, String> = BTreeMap::new();
    let mut record = |id: CardId, place: String| {
        if let Some(existing) = seen.insert(id, place.clone()) {
            errors.push(format!("Card {id} exists in both {existing} and {place}"));
        }
    };

    state.draw_deck.iter().for_each(|&id| record(id, "DRAW_DECK".into()));
    state
        .discard_pile
        .iter()
        .for_each(|&id| record(id, "DISCARD_PILE".into()));
    state
        .resolution_zone
        .iter()
        .for_each(|&id| record(id, "RESOLUTION_ZONE".into()));
    for player in &state.players {
        player
            .round
            .tableau
            .iter()
            .for_each(|&id| record(id, format!("PLAYER_TABLEAU:{}", player.id)));
    }

    for id in 0..state.cards.len() as CardId {
        if !seen.contains_key(&id) {
            errors.push(format!("Registered card {id} exists in no location"));
        }
    }
    for &id in seen.keys() {
        if id as usize >= state.cards.len() {
            errors.push(format!("Unregistered card {id} exists in a location"));
        }
    }

    for player in &state.players {
        let held = held_second_chances(state, player);
        if held > 1 {
            errors.push(format!(
                "Player {} holds {held} Second Chance cards; max is 1",
                player.id
            ));
        }
    }

    if state.phase == Phase::WaitingForDecision
        && let Some(current) = &state.current_player_id
    {
        match state.players.iter().find(|player| &player.id == current) {
            None => errors.push(format!("Current player {current} does not exist in state")),
            Some(player) if !player.is_playing() => {
                errors.push(format!(
                    "Current player {current} has status {:?}; expected PLAYING",
                    player.status()
                ));
            }
            Some(_) => {}
        }
    }

    errors
}

pub fn assert_invariants(state: &GameState) {
    let errors = invariant_errors(state);
    assert!(errors.is_empty(), "State invariant violations:\n{}", errors.join("\n"));
}

/// A mid-round state with the given cards in the draw deck, for testing selectors and scoring directly.
pub fn table(players: &[&str], mode: Mode, cards: &[RuleId]) -> GameState {
    let mut state = lobby(players, config(mode));
    state.phase = Phase::WaitingForDecision;
    state.config_locked = true;
    state.cards = cards.to_vec();
    state.draw_deck = (0..cards.len() as CardId).collect();
    state.current_player_id = Some(players[0].to_owned());
    state.round_number = 1;
    state
}

pub fn give(state: &mut GameState, player_id: &str, card_id: CardId) {
    for pile in [
        &mut state.draw_deck,
        &mut state.discard_pile,
        &mut state.resolution_zone,
    ] {
        pile.retain(|&id| id != card_id);
    }
    for player in &mut state.players {
        player.round.tableau.retain(|&id| id != card_id);
    }
    state.player_mut(player_id).round.tableau.push(card_id);
}

pub fn give_all(state: &mut GameState, player_id: &str, cards: &[CardId]) {
    for &card_id in cards {
        give(state, player_id, card_id);
    }
}

fn engine(deck: Option<&[RuleId]>) -> Engine<SeededRng> {
    let mut engine = Engine::new(SeededRng::new(1));
    engine.stacked_deck = deck.map(<[RuleId]>::to_vec);
    engine
}
