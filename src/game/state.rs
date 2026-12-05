use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::cards::{CardId, Category, RuleId};
use super::config::{GameConfig, Mode};

pub type PlayerId = String;

pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;
pub const OPEN7_REQUIRED_NUMBER_CARDS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TurnStatus {
    Playing,
    Stayed,
    Frozen,
    Busted,
    #[serde(rename = "OPEN_7")]
    Open7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    Lobby,
    RoundSetup,
    InitialDeal,
    WaitingForDecision,
    WaitingForAction,
    ForcedDraw,
    RoundScoring,
    GameOver,
}

impl Phase {
    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    pub fn is_scoring_or_over(self) -> bool {
        matches!(self, Phase::RoundScoring | Phase::GameOver)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRound {
    pub turn_status: TurnStatus,
    pub tableau: Vec<CardId>,
    /// Cards turned face down at bust; later Brutal modifiers remain face up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busted_card_ids: Option<Vec<CardId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_chasing_open7: Option<bool>,
}

impl PlayerRound {
    pub fn fresh() -> Self {
        PlayerRound {
            turn_status: TurnStatus::Playing,
            tableau: Vec::new(),
            busted_card_ids: None,
            bot_chasing_open7: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: PlayerId,
    #[serde(default)]
    pub is_bot: bool,
    pub total_score: i32,
    pub round: PlayerRound,
}

impl Player {
    pub fn new(id: impl Into<PlayerId>) -> Self {
        Player {
            id: id.into(),
            is_bot: false,
            total_score: 0,
            round: PlayerRound::fresh(),
        }
    }

    pub fn status(&self) -> TurnStatus {
        self.round.turn_status
    }

    pub fn is_playing(&self) -> bool {
        self.round.turn_status == TurnStatus::Playing
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeferredEffect {
    pub card_id: CardId,
    pub rule_id: RuleId,
    pub actor_player_id: PlayerId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AfterForcedDraw {
    None,
    ForceStay,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForcedDraw {
    pub source_card_id: CardId,
    pub source_player_id: PlayerId,
    pub source_rule_id: RuleId,
    pub target_player_id: PlayerId,
    pub cards_remaining: i32,
    pub behavior_after_completion: AfterForcedDraw,
    pub deferred_effects: Vec<DeferredEffect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAction {
    pub source_card_id: CardId,
    pub source_player_id: PlayerId,
    pub rule_id: RuleId,
    pub valid_target_ids: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_target_player_id: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_actor_card_id: Option<CardId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", rename_all_fields = "camelCase")]
pub enum Pending {
    ForcedDraw(ForcedDraw),
    Action(PendingAction),
    #[serde(rename = "OPEN_7_REWARD")]
    Open7Reward {
        player_id: PlayerId,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundScores {
    pub round_number: u32,
    pub scores: BTreeMap<PlayerId, i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub phase: Phase,
    pub config: GameConfig,
    pub config_locked: bool,
    pub players: Vec<Player>,
    pub host_player_id: PlayerId,
    /// Rule of each card instance, indexed by its CardId.
    pub cards: Vec<RuleId>,
    pub draw_deck: Vec<CardId>,
    pub discard_pile: Vec<CardId>,
    pub resolution_zone: Vec<CardId>,
    pub current_player_id: Option<PlayerId>,
    pub pending: Option<Pending>,
    pub round_number: u32,
    pub round_scores: Vec<RoundScores>,
    pub dealer_player_id: PlayerId,
    pub initial_deal_index: Option<usize>,
    pub resolution_queue: Vec<DeferredEffect>,
}

impl GameState {
    pub fn lobby(host_player_id: impl Into<PlayerId>, config: GameConfig) -> Self {
        let host_player_id = host_player_id.into();

        GameState {
            phase: Phase::Lobby,
            config,
            config_locked: false,
            players: vec![Player::new(host_player_id.clone())],
            host_player_id: host_player_id.clone(),
            cards: Vec::new(),
            draw_deck: Vec::new(),
            discard_pile: Vec::new(),
            resolution_zone: Vec::new(),
            current_player_id: None,
            pending: None,
            round_number: 0,
            round_scores: Vec::new(),
            dealer_player_id: host_player_id,
            initial_deal_index: None,
            resolution_queue: Vec::new(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.config.mode
    }

    pub fn rule(&self, card_id: CardId) -> RuleId {
        self.cards[card_id as usize]
    }

    pub fn category(&self, card_id: CardId) -> Category {
        self.rule(card_id).category()
    }

    pub fn has_player(&self, player_id: &str) -> bool {
        self.players.iter().any(|player| player.id == player_id)
    }

    pub fn player(&self, player_id: &str) -> &Player {
        self.players
            .iter()
            .find(|player| player.id == player_id)
            .unwrap_or_else(|| panic!("Unknown player: {player_id}"))
    }

    pub fn player_mut(&mut self, player_id: &str) -> &mut Player {
        self.players
            .iter_mut()
            .find(|player| player.id == player_id)
            .unwrap_or_else(|| panic!("Unknown player: {player_id}"))
    }

    pub fn owner_of(&self, card_id: CardId) -> Option<&Player> {
        self.players
            .iter()
            .find(|player| player.round.tableau.contains(&card_id))
    }

    pub fn is_seated_human(&self, player_id: &str) -> bool {
        self.players
            .iter()
            .any(|player| player.id == player_id && !player.is_bot)
    }

    pub fn player_is_bot(&self, player_id: &str) -> bool {
        self.players
            .iter()
            .any(|player| player.id == player_id && player.is_bot)
    }

    pub fn winner(&self) -> Option<&Player> {
        let top = self.players.iter().max_by_key(|player| player.total_score)?;
        let tied = self
            .players
            .iter()
            .filter(|player| player.total_score == top.total_score)
            .count();

        (top.total_score >= self.config.target_score && tied == 1).then_some(top)
    }

    /// Players after the given seat, wrapping around and ending with the seat itself.
    pub fn seats_after(&self, player_id: &str) -> Vec<PlayerId> {
        let start = self.players.iter().position(|player| player.id == player_id);
        let count = self.players.len();

        (1..=count)
            .map(|offset| {
                let index = start.map_or(offset - 1, |start| (start + offset) % count);
                self.players[index].id.clone()
            })
            .collect()
    }

    /// Moves the first draw-deck copy of `rule` to the top of the deck.
    pub fn stack_next_card(&mut self, rule: RuleId) -> bool {
        let Some(index) = self.draw_deck.iter().position(|&id| self.cards[id as usize] == rule) else {
            return false;
        };

        let card_id = self.draw_deck.remove(index);
        self.draw_deck.insert(0, card_id);

        true
    }
}
