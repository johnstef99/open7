use serde::{Deserialize, Serialize};

use super::cards::{CardId, RuleId};
use super::state::PlayerId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Open7Reward {
    #[serde(rename = "PLUS_15")]
    Plus15,
    #[serde(rename = "MINUS_15")]
    Minus15,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RoundEndReason {
    #[serde(rename = "OPEN_7")]
    Open7,
    AllPlayersTerminal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE", rename_all_fields = "camelCase")]
pub enum GameEvent {
    GameStarted {
        players: Vec<PlayerId>,
        dealer_player_id: PlayerId,
    },
    ConfigUpdated {
        by_player_id: PlayerId,
    },
    PlayerJoined {
        player_id: PlayerId,
    },
    PlayerLeft {
        player_id: PlayerId,
    },
    BotTookOver {
        player_id: PlayerId,
    },
    PlayerReturned {
        player_id: PlayerId,
    },
    HostChanged {
        player_id: PlayerId,
    },
    RoundStarted {
        round_number: u32,
        dealer_player_id: PlayerId,
    },
    CardDrawn {
        player_id: PlayerId,
        card_id: CardId,
        rule_id: RuleId,
        reshuffled: bool,
    },
    CardMoved {
        card_id: CardId,
        to_player_id: PlayerId,
    },
    CardDiscarded {
        card_id: CardId,
        from_player_id: Option<PlayerId>,
    },
    NumberAdded {
        player_id: PlayerId,
        card_id: CardId,
        value: i32,
    },
    ModifierAdded {
        player_id: PlayerId,
        card_id: CardId,
        rule_id: RuleId,
    },
    ActionDrawn {
        player_id: PlayerId,
        card_id: CardId,
        rule_id: RuleId,
    },
    ActionTargetRequired {
        source_player_id: PlayerId,
        source_card_id: CardId,
        rule_id: RuleId,
        valid_target_ids: Vec<PlayerId>,
    },
    ActionTargetSelected {
        source_player_id: PlayerId,
        target_player_id: PlayerId,
        card_id: CardId,
    },
    PlayerStayed {
        player_id: PlayerId,
    },
    PlayerFrozen {
        player_id: PlayerId,
        source_player_id: PlayerId,
    },
    PlayerBusted {
        player_id: PlayerId,
    },
    SecondChanceUsed {
        player_id: PlayerId,
        second_chance_card_id: CardId,
        duplicate_card_id: CardId,
    },
    SecondChancePassed {
        from_player_id: PlayerId,
        to_player_id: Option<PlayerId>,
        card_id: CardId,
    },
    ForcedDrawStarted {
        target_player_id: PlayerId,
        source_card_id: CardId,
        rule_id: RuleId,
        cards_remaining: i32,
    },
    ForcedDrawStep {
        target_player_id: PlayerId,
        card_id: CardId,
    },
    ForcedDrawCompleted {
        target_player_id: PlayerId,
    },
    TableauCleared {
        player_id: PlayerId,
        cleared_card_ids: Vec<CardId>,
    },
    #[serde(rename = "OPEN_7_ACHIEVED")]
    Open7Achieved {
        player_id: PlayerId,
    },
    #[serde(rename = "OPEN_7_REWARD_SELECTED")]
    Open7RewardSelected {
        player_id: PlayerId,
        choice: Open7Reward,
        target_player_id: Option<PlayerId>,
    },
    #[serde(rename = "OPEN_7_PENALTY_APPLIED")]
    Open7PenaltyApplied {
        chooser_player_id: PlayerId,
        affected_player_id: PlayerId,
        amount: i32,
    },
    CardTransferred {
        card_id: CardId,
        from_player_id: PlayerId,
        to_player_id: PlayerId,
    },
    CardSwapped {
        card_a_id: CardId,
        card_b_id: CardId,
        player_a_id: PlayerId,
        player_b_id: PlayerId,
    },
    RoundEnded {
        reason: RoundEndReason,
        player_id: Option<PlayerId>,
    },
    RoundScoreApplied {
        player_id: PlayerId,
        round_score: i32,
        total_score: i32,
    },
    GameEnded {
        winner_player_id: PlayerId,
    },
    LobbyReset {
        by_player_id: PlayerId,
    },
}
