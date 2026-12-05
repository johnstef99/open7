use serde::Serialize;

use super::cards::{CardId, Category, Deck, RuleId};
use super::config::{GameConfig, Mode};
use super::scoring::{can_stay, safe_next_card_percentage, straight_card_ids};
use super::state::{GameState, Pending, PendingAction, Phase, PlayerId, RoundScores, TurnStatus};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegalMoves {
    pub can_hit: bool,
    pub can_stay: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_action: Option<PendingActionMoves>,
    pub open7_reward_choice_required: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingActionMoves {
    pub rule_id: RuleId,
    pub valid_target_ids: Vec<PlayerId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_card_ids: Option<Vec<CardId>>,
}

pub fn legal_moves(state: &GameState, player_id: &str) -> LegalMoves {
    match &state.pending {
        Some(Pending::Action(pending)) if pending.source_player_id == player_id => LegalMoves {
            pending_action: Some(PendingActionMoves {
                rule_id: pending.rule_id,
                valid_target_ids: pending.valid_target_ids.clone(),
                valid_card_ids: valid_card_ids(state, pending),
            }),
            ..LegalMoves::default()
        },
        Some(Pending::Open7Reward { player_id: chooser }) if chooser == player_id => LegalMoves {
            open7_reward_choice_required: true,
            ..LegalMoves::default()
        },
        Some(Pending::Action(_) | Pending::Open7Reward { .. }) => LegalMoves::default(),
        _ => {
            let player = state.players.iter().find(|player| player.id == player_id);
            match player {
                Some(player)
                    if state.phase == Phase::WaitingForDecision
                        && state.current_player_id.as_deref() == Some(player_id)
                        && state.pending.is_none()
                        && player.is_playing() =>
                {
                    LegalMoves {
                        can_hit: true,
                        can_stay: can_stay(state, player),
                        ..LegalMoves::default()
                    }
                }
                _ => LegalMoves::default(),
            }
        }
    }
}

pub fn valid_card_ids(state: &GameState, pending: &PendingAction) -> Option<Vec<CardId>> {
    if !pending.rule_id.is_card_targeting() {
        return None;
    }

    if pending.rule_id == RuleId::VengeanceSwap {
        let first_owner = pending
            .chosen_actor_card_id
            .and_then(|card_id| state.owner_of(card_id))
            .map(|player| player.id.clone());

        return Some(
            state
                .players
                .iter()
                .filter(|player| matches!(player.status(), TurnStatus::Playing | TurnStatus::Stayed))
                .filter(|player| Some(&player.id) != first_owner.as_ref())
                .flat_map(|player| player.round.tableau.iter().copied())
                .collect(),
        );
    }

    let target = pending.chosen_target_player_id.as_deref()?;

    Some(state.player(target).round.tableau.clone())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicCard {
    pub id: CardId,
    pub rule_id: RuleId,
    pub category: Category,
    pub source_deck: Deck,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlayer {
    pub id: PlayerId,
    pub is_bot: bool,
    pub total_score: i32,
    pub round_status: TurnStatus,
    pub tableau: Vec<PublicCard>,
    pub straight_card_ids: Vec<CardId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_next_card_percentage: Option<Option<f64>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", rename_all_fields = "camelCase")]
pub enum PendingInteraction {
    Action {
        source_player_id: PlayerId,
        source_card_id: CardId,
        rule_id: RuleId,
        valid_target_ids: Vec<PlayerId>,
        awaiting_player_id: PlayerId,
        valid_card_ids: Option<Vec<CardId>>,
        chosen_actor_card_id: Option<CardId>,
    },
    #[serde(rename = "OPEN_7_REWARD")]
    Open7Reward {
        player_id: PlayerId,
        awaiting_player_id: PlayerId,
    },
    ForcedDraw {
        target_player_id: PlayerId,
        cards_remaining: i32,
        rule_id: RuleId,
    },
}

/// Everything about a game that every viewer may see. The draw deck order is never included.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub round_number: u32,
    pub round_scores: Vec<RoundScores>,
    pub dealer_player_id: PlayerId,
    pub current_player_id: Option<PlayerId>,
    pub config: GameConfig,
    pub config_locked: bool,
    pub host_player_id: PlayerId,
    pub players: Vec<PublicPlayer>,
    pub cards_remaining_in_deck: usize,
    pub discard_pile_count: usize,
    pub pending_interaction: Option<PendingInteraction>,
    pub winner_player_id: Option<PlayerId>,
}

impl Snapshot {
    pub fn of(state: &GameState, include_odds: bool) -> Self {
        let straights_count = state.mode() == Mode::Classic && state.config.variant_rules.straight_bonus;

        Snapshot {
            phase: state.phase,
            round_number: state.round_number,
            round_scores: state.round_scores.clone(),
            dealer_player_id: state.dealer_player_id.clone(),
            current_player_id: state.current_player_id.clone(),
            config: state.config.clone(),
            config_locked: state.config_locked,
            host_player_id: state.host_player_id.clone(),
            players: state
                .players
                .iter()
                .map(|player| PublicPlayer {
                    id: player.id.clone(),
                    is_bot: player.is_bot,
                    total_score: player.total_score,
                    round_status: player.status(),
                    tableau: player
                        .round
                        .tableau
                        .iter()
                        .map(|&id| {
                            let rule_id = state.rule(id);
                            PublicCard {
                                id,
                                rule_id,
                                category: rule_id.category(),
                                source_deck: rule_id.deck(),
                            }
                        })
                        .collect(),
                    straight_card_ids: if straights_count && player.status() != TurnStatus::Busted {
                        straight_card_ids(state, player).into_iter().collect()
                    } else {
                        Vec::new()
                    },
                    safe_next_card_percentage: include_odds.then(|| safe_next_card_percentage(state, player)),
                })
                .collect(),
            cards_remaining_in_deck: state.draw_deck.len(),
            discard_pile_count: state.discard_pile.len(),
            pending_interaction: pending_interaction(state),
            winner_player_id: (state.phase == Phase::GameOver)
                .then(|| state.winner().map(|player| player.id.clone()))
                .flatten(),
        }
    }
}

fn pending_interaction(state: &GameState) -> Option<PendingInteraction> {
    Some(match state.pending.as_ref()? {
        Pending::ForcedDraw(draw) => PendingInteraction::ForcedDraw {
            target_player_id: draw.target_player_id.clone(),
            cards_remaining: draw.cards_remaining,
            rule_id: draw.source_rule_id,
        },
        Pending::Open7Reward { player_id } => PendingInteraction::Open7Reward {
            player_id: player_id.clone(),
            awaiting_player_id: player_id.clone(),
        },
        Pending::Action(pending) => PendingInteraction::Action {
            source_player_id: pending.source_player_id.clone(),
            source_card_id: pending.source_card_id,
            rule_id: pending.rule_id,
            valid_target_ids: pending.valid_target_ids.clone(),
            awaiting_player_id: pending.source_player_id.clone(),
            valid_card_ids: valid_card_ids(state, pending),
            chosen_actor_card_id: pending.chosen_actor_card_id,
        },
    })
}
