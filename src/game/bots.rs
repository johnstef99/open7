use super::cards::{CardId, Category, RuleId};
use super::engine::Command;
use super::events::Open7Reward;
use super::rng::Rng;
use super::scoring::{can_stay, held_second_chances, round_score, safe_next_card_percentage, would_bust_from_number};
use super::state::{GameState, Pending, Phase, Player, PlayerId};
use super::view::{legal_moves, valid_card_ids};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwaitedKind {
    Decision,
    Action,
    Reward,
}

/// The player the game is waiting on, and how long they have before the server acts for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwaitedInput {
    pub player_id: PlayerId,
    pub kind: AwaitedKind,
    pub timeout_seconds: Option<u32>,
}

pub fn awaited_input(state: &GameState) -> Option<AwaitedInput> {
    if matches!(state.phase, Phase::Lobby | Phase::GameOver) {
        return None;
    }

    let config = &state.config;
    match &state.pending {
        Some(Pending::Open7Reward { player_id }) => Some(AwaitedInput {
            player_id: player_id.clone(),
            kind: AwaitedKind::Reward,
            timeout_seconds: config.action_timeout_seconds,
        }),
        Some(Pending::Action(pending)) => Some(AwaitedInput {
            player_id: pending.source_player_id.clone(),
            kind: AwaitedKind::Action,
            timeout_seconds: config.action_timeout_seconds,
        }),
        None if state.phase == Phase::WaitingForDecision => Some(AwaitedInput {
            player_id: state.current_player_id.clone()?,
            kind: AwaitedKind::Decision,
            timeout_seconds: config.turn_timeout_seconds,
        }),
        _ => None,
    }
}

/// What the server plays on behalf of a human who ran out of time.
pub fn timeout_command(state: &GameState) -> Option<(PlayerId, Command)> {
    let input = awaited_input(state)?;

    let command = match input.kind {
        AwaitedKind::Decision => {
            let player = state.player(&input.player_id);
            if state.config.auto_stay_on_timeout && can_stay(state, player) {
                Command::Stay
            } else {
                Command::Hit
            }
        }
        AwaitedKind::Reward => Command::SelectOpen7Reward {
            choice: Open7Reward::Plus15,
            target_player_id: None,
        },
        AwaitedKind::Action => {
            let Some(Pending::Action(pending)) = &state.pending else {
                return None;
            };

            match &pending.chosen_target_player_id {
                None => Command::SelectPlayerTarget {
                    target_player_id: deterministic_target(
                        state,
                        &pending.source_player_id,
                        &pending.valid_target_ids,
                    )?,
                },
                Some(target) => {
                    let choosing_own_swap_card =
                        pending.rule_id == RuleId::VengeanceSwap && pending.chosen_actor_card_id.is_none();
                    let owner = if choosing_own_swap_card {
                        &pending.source_player_id
                    } else {
                        target
                    };
                    let preferred = state.player(owner).round.tableau.first().copied();
                    let fallback = || valid_card_ids(state, pending).and_then(|ids| ids.first().copied());

                    Command::SelectCardTarget {
                        card_id: preferred.or_else(fallback)?,
                    }
                }
            }
        }
    };

    Some((input.player_id, command))
}

fn deterministic_target(state: &GameState, source_player_id: &str, valid: &[PlayerId]) -> Option<PlayerId> {
    if valid.iter().any(|id| id == source_player_id) {
        return Some(source_player_id.to_owned());
    }

    state
        .seats_after(source_player_id)
        .into_iter()
        .find(|id| valid.contains(id))
        .or_else(|| valid.first().cloned())
}

/// Bots read deck composition and face-up hands only; they never peek at the next card.
pub fn choose_bot_command(state: &mut GameState, player_id: &str, rng: &mut dyn Rng) -> Option<Command> {
    let moves = legal_moves(state, player_id);

    if moves.open7_reward_choice_required {
        return Some(Command::SelectOpen7Reward {
            choice: Open7Reward::Plus15,
            target_player_id: None,
        });
    }

    if moves.can_hit {
        // Decide once per round whether to chase Open 7, and keep chasing...
        let chasing = *state
            .player_mut(player_id)
            .round
            .bot_chasing_open7
            .get_or_insert_with(|| rng.next_int(100) < 10);
        if !moves.can_stay {
            return Some(Command::Hit);
        }

        let player = state.player(player_id);
        let score = round_score(state, player, 0);
        let safety = safe_next_card_percentage(state, player).unwrap_or(0.0);

        if chasing && safety > 0.0 {
            return Some(Command::Hit);
        }
        if score > 0 && player.total_score + score >= state.config.target_score {
            return Some(Command::Stay);
        }

        // Prefer 80–90% safety, with a 30% chance of accepting 65% for an occasional risky draw...
        let threshold = if rng.next_int(100) < 30 {
            65.0
        } else if score >= 25 {
            90.0
        } else {
            80.0
        };

        return Some(if safety >= threshold || (score <= 0 && safety > 0.0) {
            Command::Hit
        } else {
            Command::Stay
        });
    }

    let action = moves.pending_action?;
    let Some(Pending::Action(pending)) = &state.pending else {
        return None;
    };

    if let Some(card_ids) = action.valid_card_ids.filter(|ids| !ids.is_empty()) {
        let giving = action.rule_id == RuleId::VengeanceSwap && pending.chosen_actor_card_id.is_none();
        let card_id = best(&card_ids, |&card_id| {
            let target_id = &state.owner_of(card_id).expect("valid card is in a tableau").id;
            let own = target_id == player_id;
            if giving {
                return removal_value(state, target_id, card_id) * if own { 1.0 } else { -1.0 };
            }
            if action.rule_id == RuleId::VengeanceDiscard {
                let benefit = removal_value(state, target_id, card_id);
                return if own { benefit } else { -benefit };
            }
            incoming_value(state, player_id, card_id, pending.chosen_actor_card_id)
                - removal_value(state, target_id, card_id) * 0.25
        });

        return Some(Command::SelectCardTarget { card_id });
    }

    if action.valid_target_ids.is_empty() {
        return None;
    }

    let target_player_id = best(&action.valid_target_ids, |id| {
        let target = state.player(id);
        let score = f64::from(round_score(state, target, 0));
        let own = id == player_id;
        let tableau = &target.round.tableau;

        match action.rule_id {
            RuleId::ClassicSecondChance => -f64::from(target.total_score),
            RuleId::ClassicFreeze if own => {
                if score >= 25.0 {
                    score
                } else {
                    -100.0
                }
            }
            RuleId::ClassicFreeze => 25.0 - score + f64::from(target.total_score) * 0.05,
            RuleId::VengeanceDiscard => max_of(
                tableau
                    .iter()
                    .map(|&card| removal_value(state, id, card) * if own { 1.0 } else { -1.0 }),
            ),
            RuleId::VengeanceSteal | RuleId::VengeanceSwap => {
                max_of(tableau.iter().map(|&card| incoming_value(state, player_id, card, None)))
            }
            // Prefer imposing forced draws on an opponent with points to lose...
            _ if own => -1000.0,
            _ => score + f64::from(target.total_score) * 0.1 - held_second_chances(state, target) as f64 * 20.0,
        }
    });

    Some(Command::SelectPlayerTarget { target_player_id })
}

fn best<T: Clone>(items: &[T], value: impl Fn(&T) -> f64) -> T {
    let mut winner = &items[0];
    let mut winning = value(winner);
    for item in &items[1..] {
        let candidate = value(item);
        if candidate > winning {
            winner = item;
            winning = candidate;
        }
    }
    winner.clone()
}

fn max_of(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}

fn hand_value(state: &GameState, player: &Player) -> f64 {
    f64::from(round_score(state, player, 0)) + held_second_chances(state, player) as f64 * 15.0
}

fn with_tableau(player: &Player, tableau: Vec<CardId>) -> Player {
    let mut preview = player.clone();
    preview.round.tableau = tableau;
    preview
}

fn removal_value(state: &GameState, player_id: &str, card_id: CardId) -> f64 {
    let player = state.player(player_id);
    let without: Vec<CardId> = player
        .round
        .tableau
        .iter()
        .copied()
        .filter(|&id| id != card_id)
        .collect();

    hand_value(state, &with_tableau(player, without)) - hand_value(state, player)
}

fn incoming_value(state: &GameState, player_id: &str, card_id: CardId, outgoing: Option<CardId>) -> f64 {
    let player = state.player(player_id);
    let kept: Vec<CardId> = player
        .round
        .tableau
        .iter()
        .copied()
        .filter(|&id| Some(id) != outgoing)
        .collect();
    let preview = with_tableau(player, kept.clone());

    let rule = state.rule(card_id);
    let duplicate_penalty = if rule.category() == Category::Number && would_bust_from_number(state, &preview, rule) {
        40.0
    } else {
        0.0
    };

    let mut received = kept;
    received.push(card_id);

    hand_value(state, &with_tableau(player, received)) - hand_value(state, player) - duplicate_penalty
}
