use std::collections::BTreeMap;

use super::config::Mode;
use super::engine::{IllegalCommand, Table};
use super::events::{GameEvent, RoundEndReason};
use super::resolution::Zone;
use super::scoring::round_score;
use super::state::{Pending, Phase, PlayerId, PlayerRound, RoundScores, TurnStatus};

impl Table<'_> {
    pub fn start_round(&mut self) {
        for player in &mut self.state.players {
            player.round = PlayerRound::fresh();
        }
        self.state.resolution_queue.clear();
        self.state.initial_deal_index = Some(0);
        self.state.phase = Phase::RoundSetup;
        self.emit(GameEvent::RoundStarted {
            round_number: self.state.round_number,
            dealer_player_id: self.state.dealer_player_id.clone(),
        });
        self.state.phase = Phase::InitialDeal;
    }

    pub fn start_next_round(&mut self) -> Result<(), IllegalCommand> {
        if self.state.phase != Phase::RoundScoring || self.state.pending.is_some() {
            return Err(IllegalCommand("The current round is not ready to advance".to_owned()));
        }

        self.state.dealer_player_id = self.state.seats_after(&self.state.dealer_player_id)[0].clone();
        self.state.round_number += 1;
        self.clean_up_round();
        self.start_round();

        Ok(())
    }

    fn clean_up_round(&mut self) {
        let tableaus: Vec<(PlayerId, Vec<u32>)> = self
            .state
            .players
            .iter()
            .map(|player| (player.id.clone(), player.round.tableau.clone()))
            .collect();

        for (player_id, cards) in tableaus {
            for card_id in cards {
                self.move_card(card_id, Zone::Discard);
                self.emit(GameEvent::CardDiscarded {
                    card_id,
                    from_player_id: Some(player_id.clone()),
                });
            }
        }
    }

    pub fn deal_one_initial_card(&mut self) {
        let seats: Vec<PlayerId> = if self.state.mode() == Mode::Vengeance {
            self.state.seats_after(&self.state.dealer_player_id)
        } else {
            self.state.players.iter().map(|player| player.id.clone()).collect()
        };

        let index = match self.state.initial_deal_index {
            Some(index) if index < seats.len() => index,
            _ => {
                self.state.initial_deal_index = None;
                self.enter_normal_turns();
                return;
            }
        };

        let player_id = &seats[index];
        self.state.initial_deal_index = Some(index + 1);
        if !self.state.player(player_id).is_playing() {
            return;
        }

        let Some(card_id) = self.draw_top_card(player_id) else {
            self.end_round(RoundEndReason::AllPlayersTerminal, None);
            return;
        };
        self.resolve_drawn_card(player_id, card_id);
    }

    fn enter_normal_turns(&mut self) {
        let dealer = self.state.dealer_player_id.clone();
        self.advance_turn_from(&dealer);
    }

    pub fn advance_turn_from(&mut self, from_player_id: &str) {
        let next = self
            .state
            .seats_after(from_player_id)
            .into_iter()
            .find(|id| self.state.player(id).is_playing());

        match next {
            Some(next) => {
                self.state.current_player_id = Some(next);
                self.state.phase = Phase::WaitingForDecision;
            }
            None => self.end_round(RoundEndReason::AllPlayersTerminal, None),
        }
    }

    pub fn resume_outer_flow(&mut self, actor_player_id: &str) {
        if self.state.initial_deal_index.is_some() || !self.state.resolution_queue.is_empty() {
            return;
        }

        let from = match (self.state.mode(), &self.state.current_player_id) {
            (Mode::Vengeance, Some(current)) => current.clone(),
            _ => actor_player_id.to_owned(),
        };
        self.advance_turn_from(&from);
    }

    pub fn end_round(&mut self, reason: RoundEndReason, open7_player_id: Option<&str>) {
        if self.state.phase.is_scoring_or_over() {
            return;
        }

        self.state.pending = None;
        self.state.resolution_queue.clear();
        while let Some(&card_id) = self.state.resolution_zone.first() {
            self.discard_from_zone(card_id);
        }

        self.emit(GameEvent::RoundEnded {
            reason,
            player_id: open7_player_id.map(str::to_owned),
        });
        self.state.phase = Phase::RoundScoring;

        if let Some(player_id) = open7_player_id
            && reason == RoundEndReason::Open7
            && self.state.config.variant_rules.open7_penalty
        {
            self.state.pending = Some(Pending::Open7Reward {
                player_id: player_id.to_owned(),
            });
            return;
        }

        self.finalize_scoring(&[]);
    }

    pub fn finalize_scoring(&mut self, adjustments: &[(PlayerId, i32)]) {
        let automatic_open7_bonus = !self.state.config.variant_rules.open7_penalty;
        let mut scores = BTreeMap::new();

        for index in 0..self.state.players.len() {
            let player = &self.state.players[index];
            let chosen: i32 = adjustments
                .iter()
                .filter(|(id, _)| *id == player.id)
                .map(|(_, amount)| amount)
                .sum();
            let bonus = if player.status() == TurnStatus::Open7 && automatic_open7_bonus {
                15
            } else {
                0
            };
            let score = round_score(&self.state, player, chosen + bonus);

            let player = &mut self.state.players[index];
            player.total_score += score;
            scores.insert(player.id.clone(), score);

            let event = GameEvent::RoundScoreApplied {
                player_id: player.id.clone(),
                round_score: score,
                total_score: player.total_score,
            };
            self.emit(event);
        }

        self.state.round_scores.push(RoundScores {
            round_number: self.state.round_number,
            scores,
        });
        self.state.current_player_id = None;

        if let Some(winner) = self.state.winner() {
            let winner_player_id = winner.id.clone();
            self.state.phase = Phase::GameOver;
            self.state.pending = None;
            self.emit(GameEvent::GameEnded { winner_player_id });
            return;
        }

        // Keep the finished round visible; a seated player explicitly starts the next one...
        self.state.phase = Phase::RoundScoring;
    }
}
