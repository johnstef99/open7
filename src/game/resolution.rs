use super::cards::{CardId, Category, Deck, RuleId};
use super::config::Mode;
use super::engine::Table;
use super::events::{GameEvent, RoundEndReason};
use super::rng::shuffle;
use super::scoring::{held_second_chances, open7_progress, would_bust_from_number};
use super::state::{
    AfterForcedDraw, DeferredEffect, ForcedDraw, GameState, OPEN7_REQUIRED_NUMBER_CARDS, Pending, PendingAction, Phase,
    PlayerId, TurnStatus,
};

/// Where a card can be moved to.
pub(super) enum Zone<'a> {
    Discard,
    Resolution,
    Tableau(&'a str),
}

impl Table<'_> {
    pub fn draw_top_card(&mut self, player_id: &str) -> Option<CardId> {
        let mut reshuffled = false;
        if self.state.draw_deck.is_empty() {
            if self.state.discard_pile.is_empty() {
                return None;
            }
            let mut cards = std::mem::take(&mut self.state.discard_pile);
            shuffle(&mut cards, self.rng);
            self.state.draw_deck = cards;
            reshuffled = true;
        }

        let card_id = self.state.draw_deck.remove(0);
        self.state.resolution_zone.push(card_id);
        self.emit(GameEvent::CardDrawn {
            player_id: player_id.to_owned(),
            card_id,
            rule_id: self.state.rule(card_id),
            reshuffled,
        });

        Some(card_id)
    }

    pub fn move_card(&mut self, card_id: CardId, zone: Zone) {
        remove_from_current_location(&mut self.state, card_id);

        match zone {
            Zone::Discard => self.state.discard_pile.push(card_id),
            Zone::Resolution => self.state.resolution_zone.push(card_id),
            Zone::Tableau(player_id) => self.state.player_mut(player_id).round.tableau.push(card_id),
        }
    }

    pub fn discard_from_zone(&mut self, card_id: CardId) {
        self.move_card(card_id, Zone::Discard);
        self.emit(GameEvent::CardDiscarded {
            card_id,
            from_player_id: None,
        });
    }

    pub fn discard_from_tableau(&mut self, player_id: &str, card_id: CardId) {
        self.move_card(card_id, Zone::Discard);
        self.emit(GameEvent::CardDiscarded {
            card_id,
            from_player_id: Some(player_id.to_owned()),
        });
    }

    pub fn place_in_tableau(&mut self, player_id: &str, card_id: CardId) {
        self.move_card(card_id, Zone::Tableau(player_id));
        self.emit(GameEvent::CardMoved {
            card_id,
            to_player_id: player_id.to_owned(),
        });
    }

    pub fn resolve_drawn_card(&mut self, player_id: &str, card_id: CardId) {
        let rule = self.state.rule(card_id);
        let in_forced_draw = matches!(self.state.pending, Some(Pending::ForcedDraw(_)));

        match rule.category() {
            Category::Number => self.resolve_number_card(player_id, card_id, true),
            Category::Modifier if rule.deck() == Deck::Vengeance && self.state.mode() != Mode::Mixed => {
                self.handle_action_card(player_id, card_id, in_forced_draw);
            }
            Category::Modifier => {
                self.place_in_tableau(player_id, card_id);
                self.emit(GameEvent::ModifierAdded {
                    player_id: player_id.to_owned(),
                    card_id,
                    rule_id: rule,
                });
            }
            Category::Action => {
                self.emit(GameEvent::ActionDrawn {
                    player_id: player_id.to_owned(),
                    card_id,
                    rule_id: rule,
                });
                let targets_this_player = matches!(
                    &self.state.pending,
                    Some(Pending::ForcedDraw(draw)) if draw.target_player_id == player_id
                );
                self.handle_action_card(player_id, card_id, targets_this_player);
            }
        }
    }

    fn resolve_number_card(&mut self, player_id: &str, card_id: CardId, check_open7: bool) {
        let rule = self.state.rule(card_id);
        if rule == RuleId::VengeanceUnlucky7 {
            self.resolve_unlucky_seven(player_id, card_id);
            return;
        }

        let player = self.state.player(player_id);
        if would_bust_from_number(&self.state, player, rule) {
            let second_chance = player
                .round
                .tableau
                .iter()
                .copied()
                .find(|&id| self.state.rule(id) == RuleId::ClassicSecondChance);

            if let Some(second_chance_card_id) = second_chance {
                self.discard_from_tableau(player_id, second_chance_card_id);
                self.discard_from_zone(card_id);
                self.emit(GameEvent::SecondChanceUsed {
                    player_id: player_id.to_owned(),
                    second_chance_card_id,
                    duplicate_card_id: card_id,
                });
                return;
            }

            self.place_in_tableau(player_id, card_id);
            let round = &mut self.state.player_mut(player_id).round;
            round.turn_status = TurnStatus::Busted;
            round.busted_card_ids = Some(round.tableau.clone());
            self.emit(GameEvent::PlayerBusted {
                player_id: player_id.to_owned(),
            });
            return;
        }

        self.place_in_tableau(player_id, card_id);
        self.emit(GameEvent::NumberAdded {
            player_id: player_id.to_owned(),
            card_id,
            value: rule.number_value().unwrap_or_default(),
        });

        if check_open7 && open7_progress(&self.state, self.state.player(player_id)) >= OPEN7_REQUIRED_NUMBER_CARDS {
            self.achieve_open7(player_id);
        }
    }

    /// Receiving Unlucky 7 clears every Number and Modifier card and keeps the 7; it never busts as a duplicate.
    fn resolve_unlucky_seven(&mut self, player_id: &str, card_id: CardId) {
        let cleared: Vec<CardId> = self
            .state
            .player(player_id)
            .round
            .tableau
            .iter()
            .copied()
            .filter(|&id| matches!(self.state.category(id), Category::Number | Category::Modifier))
            .collect();

        for &id in &cleared {
            self.discard_from_tableau(player_id, id);
        }
        self.place_in_tableau(player_id, card_id);

        if !cleared.is_empty() {
            self.emit(GameEvent::TableauCleared {
                player_id: player_id.to_owned(),
                cleared_card_ids: cleared,
            });
        }
    }

    pub fn check_open7_after_ownership_change(&mut self, player_id: &str) {
        if self.state.phase.is_scoring_or_over() {
            return;
        }

        let player = self.state.player(player_id);
        if matches!(player.status(), TurnStatus::Playing | TurnStatus::Stayed)
            && open7_progress(&self.state, player) >= OPEN7_REQUIRED_NUMBER_CARDS
        {
            self.achieve_open7(player_id);
        }
    }

    fn achieve_open7(&mut self, player_id: &str) {
        self.state.player_mut(player_id).round.turn_status = TurnStatus::Open7;
        self.emit(GameEvent::Open7Achieved {
            player_id: player_id.to_owned(),
        });
        self.end_round(RoundEndReason::Open7, Some(player_id));
    }

    fn handle_action_card(&mut self, source_player_id: &str, card_id: CardId, defer_into_forced_draw: bool) {
        let rule = self.state.rule(card_id);
        if rule == RuleId::ClassicSecondChance {
            self.handle_second_chance(source_player_id, card_id);
            return;
        }

        if defer_into_forced_draw && let Some(Pending::ForcedDraw(draw)) = &mut self.state.pending {
            draw.deferred_effects.push(DeferredEffect {
                card_id,
                rule_id: rule,
                actor_player_id: source_player_id.to_owned(),
            });
            return;
        }

        let valid_target_ids = valid_targets(&self.state, card_id, source_player_id);
        if valid_target_ids.is_empty() {
            self.discard_from_zone(card_id);
            return;
        }

        let preset_target =
            (rule.is_card_targeting() && valid_target_ids.len() == 1).then(|| valid_target_ids[0].clone());
        self.await_action(source_player_id, card_id, valid_target_ids, preset_target);
    }

    fn handle_second_chance(&mut self, source_player_id: &str, card_id: CardId) {
        if held_second_chances(&self.state, self.state.player(source_player_id)) == 0 {
            self.place_in_tableau(source_player_id, card_id);
            return;
        }

        let recipients = valid_targets(&self.state, card_id, source_player_id);
        if recipients.is_empty() {
            self.discard_from_zone(card_id);
            self.emit(GameEvent::SecondChancePassed {
                from_player_id: source_player_id.to_owned(),
                to_player_id: None,
                card_id,
            });
            return;
        }

        self.await_action(source_player_id, card_id, recipients, None);
    }

    fn await_action(
        &mut self,
        source_player_id: &str,
        card_id: CardId,
        valid_target_ids: Vec<PlayerId>,
        chosen_target_player_id: Option<PlayerId>,
    ) {
        let rule_id = self.state.rule(card_id);
        self.state.pending = Some(Pending::Action(PendingAction {
            source_card_id: card_id,
            source_player_id: source_player_id.to_owned(),
            rule_id,
            valid_target_ids: valid_target_ids.clone(),
            chosen_target_player_id,
            chosen_actor_card_id: None,
        }));
        self.state.phase = Phase::WaitingForAction;
        self.emit(GameEvent::ActionTargetRequired {
            source_player_id: source_player_id.to_owned(),
            source_card_id: card_id,
            rule_id,
            valid_target_ids,
        });
    }

    pub fn execute_action_on_target(
        &mut self,
        source_player_id: &str,
        rule: RuleId,
        source_card_id: CardId,
        target: &str,
    ) {
        if rule.category() == Category::Modifier {
            self.place_in_tableau(target, source_card_id);
            self.emit(GameEvent::ModifierAdded {
                player_id: target.to_owned(),
                card_id: source_card_id,
                rule_id: rule,
            });
            return;
        }

        match rule {
            RuleId::ClassicFreeze => {
                self.discard_from_zone(source_card_id);
                if self.state.player(target).is_playing() {
                    self.state.player_mut(target).round.turn_status = TurnStatus::Frozen;
                    self.emit(GameEvent::PlayerFrozen {
                        player_id: target.to_owned(),
                        source_player_id: source_player_id.to_owned(),
                    });
                }
            }
            RuleId::ClassicFlipThree => {
                self.start_forced_draw(source_card_id, source_player_id, target, 3, AfterForcedDraw::None);
            }
            RuleId::ClassicSecondChance => {
                self.move_card(source_card_id, Zone::Tableau(target));
                self.emit(GameEvent::CardMoved {
                    card_id: source_card_id,
                    to_player_id: target.to_owned(),
                });
                self.emit(GameEvent::SecondChancePassed {
                    from_player_id: source_player_id.to_owned(),
                    to_player_id: Some(target.to_owned()),
                    card_id: source_card_id,
                });
            }
            RuleId::VengeanceJustOneMore => {
                self.start_forced_draw(source_card_id, source_player_id, target, 1, AfterForcedDraw::ForceStay);
            }
            RuleId::VengeanceFlipFour => {
                self.start_forced_draw(source_card_id, source_player_id, target, 4, AfterForcedDraw::None);
            }
            _ => unreachable!("{rule:?} requires card-target selection"),
        }
    }

    pub fn execute_steal(&mut self, thief: &str, victim: &str, stolen_card_id: CardId, action_card_id: CardId) {
        self.discard_from_zone(action_card_id);
        self.move_card(stolen_card_id, Zone::Tableau(thief));
        self.emit(GameEvent::CardTransferred {
            card_id: stolen_card_id,
            from_player_id: victim.to_owned(),
            to_player_id: thief.to_owned(),
        });
        self.state.pending = None;

        if thief != victim {
            self.receive_transferred_card(thief, stolen_card_id);
        }
    }

    pub fn execute_swap(
        &mut self,
        player_a: &str,
        player_b: &str,
        card_a: CardId,
        card_b: CardId,
        action_card_id: CardId,
    ) {
        self.discard_from_zone(action_card_id);
        self.move_card(card_a, Zone::Tableau(player_b));
        self.move_card(card_b, Zone::Tableau(player_a));
        self.emit(GameEvent::CardSwapped {
            card_a_id: card_a,
            card_b_id: card_b,
            player_a_id: player_a.to_owned(),
            player_b_id: player_b.to_owned(),
        });
        self.state.pending = None;

        self.receive_transferred_card(player_b, card_a);
        self.receive_transferred_card(player_a, card_b);
    }

    pub fn execute_discard_action(&mut self, target: &str, card_id: CardId, action_card_id: CardId) {
        self.discard_from_zone(action_card_id);
        self.discard_from_tableau(target, card_id);
        self.state.pending = None;
    }

    fn receive_transferred_card(&mut self, player_id: &str, card_id: CardId) {
        if self.state.category(card_id) != Category::Number {
            return;
        }

        self.move_card(card_id, Zone::Resolution);
        self.resolve_number_card(player_id, card_id, false);
    }

    fn start_forced_draw(
        &mut self,
        source_card_id: CardId,
        source_player_id: &str,
        target_player_id: &str,
        cards: i32,
        after: AfterForcedDraw,
    ) {
        self.discard_from_zone(source_card_id);

        let source_rule_id = self.state.rule(source_card_id);
        self.state.pending = Some(Pending::ForcedDraw(ForcedDraw {
            source_card_id,
            source_player_id: source_player_id.to_owned(),
            source_rule_id,
            target_player_id: target_player_id.to_owned(),
            cards_remaining: cards,
            behavior_after_completion: after,
            deferred_effects: Vec::new(),
        }));
        self.state.phase = Phase::ForcedDraw;

        self.emit(GameEvent::ForcedDrawStarted {
            target_player_id: target_player_id.to_owned(),
            source_card_id,
            rule_id: source_rule_id,
            cards_remaining: cards,
        });
    }

    pub fn step_forced_draw(&mut self) {
        let Some(Pending::ForcedDraw(draw)) = &self.state.pending else {
            return;
        };
        let target = draw.target_player_id.clone();

        if draw.cards_remaining <= 0 {
            self.complete_forced_draw();
            return;
        }
        if matches!(
            self.state.player(&target).status(),
            TurnStatus::Busted | TurnStatus::Frozen
        ) {
            self.abort_forced_draw();
            return;
        }

        let Some(card_id) = self.draw_top_card(&target) else {
            self.state.pending = None;
            self.end_round(RoundEndReason::AllPlayersTerminal, None);
            return;
        };

        self.emit(GameEvent::ForcedDrawStep {
            target_player_id: target.clone(),
            card_id,
        });
        self.resolve_drawn_card(&target, card_id);

        if self.state.phase.is_scoring_or_over() {
            return;
        }
        if self.state.player(&target).status() == TurnStatus::Busted {
            self.abort_forced_draw();
            return;
        }

        // A Second Chance hand-off may have replaced the draw; only the draw still pending counts down...
        if let Some(Pending::ForcedDraw(draw)) = &mut self.state.pending {
            draw.cards_remaining -= 1;
            if draw.cards_remaining <= 0 {
                self.complete_forced_draw();
            }
        }
    }

    fn abort_forced_draw(&mut self) {
        let Some(Pending::ForcedDraw(draw)) = self.state.pending.take() else {
            return;
        };

        for deferred in &draw.deferred_effects {
            if self.state.resolution_zone.contains(&deferred.card_id) {
                self.discard_from_zone(deferred.card_id);
            }
        }

        self.resume_outer_flow(&draw.source_player_id);
    }

    fn complete_forced_draw(&mut self) {
        let Some(Pending::ForcedDraw(draw)) = self.state.pending.take() else {
            return;
        };

        if draw.behavior_after_completion == AfterForcedDraw::ForceStay
            && self.state.player(&draw.target_player_id).is_playing()
        {
            self.state.player_mut(&draw.target_player_id).round.turn_status = TurnStatus::Stayed;
            self.emit(GameEvent::PlayerStayed {
                player_id: draw.target_player_id.clone(),
            });
        }

        self.emit(GameEvent::ForcedDrawCompleted {
            target_player_id: draw.target_player_id.clone(),
        });

        let queued = std::mem::take(&mut self.state.resolution_queue);
        self.state.resolution_queue = draw.deferred_effects.into_iter().chain(queued).collect();

        if self.state.resolution_queue.is_empty() {
            self.resume_outer_flow(&draw.source_player_id);
        }
    }

    pub fn drain_resolution_queue(&mut self) {
        if self.state.pending.is_some() || self.state.resolution_queue.is_empty() {
            return;
        }

        let deferred = self.state.resolution_queue.remove(0);
        self.begin_deferred_action(deferred);
    }

    fn begin_deferred_action(&mut self, deferred: DeferredEffect) {
        let valid_target_ids = valid_targets(&self.state, deferred.card_id, &deferred.actor_player_id);
        let actor_busted = self.state.player(&deferred.actor_player_id).status() == TurnStatus::Busted;

        if valid_target_ids.is_empty() || actor_busted {
            self.discard_from_zone(deferred.card_id);
            return;
        }

        let preset = matches!(deferred.rule_id, RuleId::VengeanceSteal | RuleId::VengeanceDiscard)
            && valid_target_ids.len() == 1;
        let preset_target = preset.then(|| valid_target_ids[0].clone());

        self.await_action(
            &deferred.actor_player_id,
            deferred.card_id,
            valid_target_ids,
            preset_target,
        );
    }
}

pub fn valid_targets(state: &GameState, card_id: CardId, source_player_id: &str) -> Vec<PlayerId> {
    let rule = state.rule(card_id);
    let mixed = state.mode() == Mode::Mixed;
    let ids = |filter: &dyn Fn(&super::state::Player) -> bool| -> Vec<PlayerId> {
        state
            .players
            .iter()
            .filter(|player| filter(player))
            .map(|player| player.id.clone())
            .collect()
    };

    if rule.category() == Category::Modifier && rule.deck() == Deck::Vengeance {
        let brutal = state.config.variant_rules.brutal_modifier_targeting;
        return ids(&|player| player.status() != TurnStatus::Busted || brutal);
    }

    let card_target_owner = |player: &super::state::Player| {
        matches!(player.status(), TurnStatus::Playing | TurnStatus::Stayed) && !player.round.tableau.is_empty()
    };

    match rule {
        RuleId::ClassicFreeze | RuleId::ClassicFlipThree => ids(&|player| player.is_playing()),
        RuleId::ClassicSecondChance => ids(&|player| {
            player.id != source_player_id && player.is_playing() && held_second_chances(state, player) == 0
        }),
        RuleId::VengeanceJustOneMore | RuleId::VengeanceFlipFour => ids(&|player| {
            (!mixed || player.id != source_player_id)
                && matches!(player.status(), TurnStatus::Playing | TurnStatus::Stayed)
        }),
        RuleId::VengeanceSteal => ids(&|player| card_target_owner(player) && (!mixed || player.id != source_player_id)),
        RuleId::VengeanceSwap => {
            let owners = ids(&card_target_owner);
            if owners.len() >= 2 { owners } else { Vec::new() }
        }
        RuleId::VengeanceDiscard => ids(&card_target_owner),
        _ => Vec::new(),
    }
}

fn remove_from_current_location(state: &mut GameState, card_id: CardId) {
    let piles = [
        &mut state.draw_deck,
        &mut state.discard_pile,
        &mut state.resolution_zone,
    ]
    .into_iter()
    .chain(state.players.iter_mut().map(|player| &mut player.round.tableau));

    for pile in piles {
        if let Some(index) = pile.iter().position(|&id| id == card_id) {
            pile.remove(index);
            return;
        }
    }

    panic!("Card {card_id} has no location");
}
