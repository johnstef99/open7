use serde::{Deserialize, Serialize};

use super::cards::{CardId, Category, RuleId};
use super::config::GameConfig;
use super::events::{GameEvent, Open7Reward, RoundEndReason};
use super::rng::{Rng, SecureRng, shuffle};
use super::scoring::can_stay;
use super::state::{GameState, MAX_PLAYERS, MIN_PLAYERS, Pending, Phase, Player, PlayerId, PlayerRound, TurnStatus};
use super::view::{legal_moves, valid_card_ids};

const MAX_AUTOMATIC_STEPS: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE", rename_all_fields = "camelCase")]
pub enum Command {
    SetConfig {
        config: GameConfig,
    },
    StartGame,
    StartNextRound,
    AddPlayer,
    Leave,
    ResetToLobby,
    PlayAgain,
    Hit,
    Stay,
    SelectPlayerTarget {
        target_player_id: PlayerId,
    },
    SelectCardTarget {
        card_id: CardId,
    },
    #[serde(rename = "SELECT_OPEN_7_REWARD")]
    SelectOpen7Reward {
        choice: Open7Reward,
        #[serde(default)]
        target_player_id: Option<PlayerId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct IllegalCommand(pub String);

pub type CommandResult = Result<(), IllegalCommand>;

fn illegal<T>(message: impl Into<String>) -> Result<T, IllegalCommand> {
    Err(IllegalCommand(message.into()))
}

#[derive(Debug)]
pub struct Outcome {
    pub state: GameState,
    pub events: Vec<GameEvent>,
}

/// The authoritative rules engine: clients send intentions, the engine decides everything else.
pub struct Engine<R: Rng = SecureRng> {
    pub rng: R,
    /// Exact deck order for tests; production games always shuffle.
    pub stacked_deck: Option<Vec<RuleId>>,
}

impl Engine<SecureRng> {
    pub fn secure() -> Self {
        Engine {
            rng: SecureRng,
            stacked_deck: None,
        }
    }
}

impl<R: Rng> Engine<R> {
    pub fn new(rng: R) -> Self {
        Engine {
            rng,
            stacked_deck: None,
        }
    }

    pub fn dispatch(
        &mut self,
        state: &GameState,
        player_id: &str,
        command: Command,
    ) -> Result<Outcome, IllegalCommand> {
        let mut table = Table {
            state: state.clone(),
            rng: &mut self.rng,
            stacked_deck: self.stacked_deck.as_deref(),
            events: Vec::new(),
        };

        table.route(player_id, command)?;

        Ok(Outcome {
            state: table.state,
            events: table.events,
        })
    }
}

/// A game state being mutated by a single command, collecting the events it causes.
pub(super) struct Table<'a> {
    pub state: GameState,
    pub rng: &'a mut dyn Rng,
    stacked_deck: Option<&'a [RuleId]>,
    pub events: Vec<GameEvent>,
}

impl Table<'_> {
    pub fn emit(&mut self, event: GameEvent) {
        self.events.push(event);
    }

    fn route(&mut self, player_id: &str, command: Command) -> CommandResult {
        match command {
            Command::SetConfig { config } => {
                self.require_phase(Phase::Lobby)?;
                self.require_host(player_id)?;
                if self.state.config_locked {
                    return illegal("Configuration is locked");
                }
                self.require_valid_config(&config)?;
                self.state.config = config;
                self.emit(GameEvent::ConfigUpdated {
                    by_player_id: player_id.to_owned(),
                });
                Ok(())
            }
            Command::StartGame => {
                self.require_phase(Phase::Lobby)?;
                self.require_host(player_id)?;
                self.start_game()
            }
            Command::StartNextRound => {
                self.require_phase(Phase::RoundScoring)?;
                self.require_seated(player_id)?;
                self.start_next_round()?;
                self.advance_flow();
                Ok(())
            }
            Command::AddPlayer => self.add_player(player_id),
            Command::Leave => self.leave(player_id),
            Command::ResetToLobby => {
                self.require_phase(Phase::GameOver)?;
                self.require_host(player_id)?;
                self.reset_to_lobby(player_id);
                Ok(())
            }
            Command::PlayAgain => {
                self.require_phase(Phase::GameOver)?;
                self.require_host(player_id)?;
                self.reset_to_lobby(player_id);
                self.start_game()
            }
            Command::Hit => self.hit(player_id),
            Command::Stay => self.stay(player_id),
            Command::SelectPlayerTarget { target_player_id } => self.select_player_target(player_id, &target_player_id),
            Command::SelectCardTarget { card_id } => self.select_card_target(player_id, card_id),
            Command::SelectOpen7Reward {
                choice,
                target_player_id,
            } => self.select_open7_reward(player_id, choice, target_player_id),
        }
    }

    fn require_phase(&self, phase: Phase) -> CommandResult {
        if self.state.phase != phase {
            return illegal(format!("Command requires phase {}", phase.name()));
        }
        Ok(())
    }

    fn require_host(&self, player_id: &str) -> CommandResult {
        if self.state.host_player_id != player_id {
            return illegal("Only the host may perform this command");
        }
        Ok(())
    }

    fn require_seated(&self, player_id: &str) -> CommandResult {
        if !self.state.has_player(player_id) {
            return illegal(format!("{player_id} is not seated"));
        }
        Ok(())
    }

    fn require_valid_config(&self, config: &GameConfig) -> CommandResult {
        let errors = config.errors();
        if !errors.is_empty() {
            return illegal(format!("Invalid configuration: {}", errors.join("; ")));
        }
        Ok(())
    }

    fn start_game(&mut self) -> CommandResult {
        self.require_valid_config(&self.state.config.clone())?;
        if self.state.players.len() < MIN_PLAYERS {
            return illegal(format!(
                "At least {MIN_PLAYERS} players are required to start (have {})",
                self.state.players.len()
            ));
        }

        let deck = match self.stacked_deck {
            Some(deck) => deck.to_vec(),
            None => {
                let mut deck = self.state.mode().deck();
                shuffle(&mut deck, self.rng);
                deck
            }
        };

        let state = &mut self.state;
        state.draw_deck = (0..deck.len() as CardId).collect();
        state.cards = deck;
        state.round_scores.clear();
        state.discard_pile.clear();
        state.resolution_zone.clear();
        state.config_locked = true;
        state.round_number = 1;
        state.current_player_id = None;
        state.pending = None;
        state.resolution_queue.clear();
        state.initial_deal_index = None;

        self.emit(GameEvent::GameStarted {
            players: self.state.players.iter().map(|player| player.id.clone()).collect(),
            dealer_player_id: self.state.dealer_player_id.clone(),
        });

        self.start_round();
        self.advance_flow();

        Ok(())
    }

    fn reset_to_lobby(&mut self, player_id: &str) {
        let state = &mut self.state;
        for player in &mut state.players {
            player.total_score = 0;
            player.round = PlayerRound::fresh();
        }

        state.cards.clear();
        state.round_scores.clear();
        state.draw_deck.clear();
        state.discard_pile.clear();
        state.resolution_zone.clear();
        state.resolution_queue.clear();
        state.pending = None;
        state.initial_deal_index = None;
        state.current_player_id = None;
        state.dealer_player_id = state.players[0].id.clone();
        state.round_number = 0;
        state.config_locked = false;
        state.phase = Phase::Lobby;

        self.emit(GameEvent::LobbyReset {
            by_player_id: player_id.to_owned(),
        });
    }

    fn add_player(&mut self, player_id: &str) -> CommandResult {
        self.require_phase(Phase::Lobby)?;
        if self.state.has_player(player_id) {
            return illegal(format!("{player_id} is already seated"));
        }
        if self.state.players.len() >= MAX_PLAYERS {
            return illegal(format!("Room is full (max {MAX_PLAYERS} players)"));
        }

        self.state.players.push(Player::new(player_id));
        self.emit(GameEvent::PlayerJoined {
            player_id: player_id.to_owned(),
        });

        Ok(())
    }

    fn leave(&mut self, player_id: &str) -> CommandResult {
        self.require_phase(Phase::Lobby)?;
        let Some(index) = self.state.players.iter().position(|player| player.id == player_id) else {
            return illegal(format!("{player_id} is not seated"));
        };

        self.state.players.remove(index);
        self.emit(GameEvent::PlayerLeft {
            player_id: player_id.to_owned(),
        });

        if self.state.host_player_id == player_id
            && let Some(first) = self.state.players.first()
        {
            self.state.host_player_id = first.id.clone();
            self.state.dealer_player_id = first.id.clone();
        }

        Ok(())
    }

    fn hit(&mut self, player_id: &str) -> CommandResult {
        self.require_decision_turn(player_id)?;
        if !legal_moves(&self.state, player_id).can_hit {
            return illegal("HIT is not legal right now");
        }

        let Some(card_id) = self.draw_top_card(player_id) else {
            self.end_round(RoundEndReason::AllPlayersTerminal, None);
            self.advance_flow();
            return Ok(());
        };

        self.resolve_drawn_card(player_id, card_id);

        if self.state.phase == Phase::WaitingForDecision
            && self.state.pending.is_none()
            && self.state.current_player_id.as_deref() == Some(player_id)
        {
            self.advance_turn_from(player_id);
        }
        self.advance_flow();

        Ok(())
    }

    fn stay(&mut self, player_id: &str) -> CommandResult {
        self.require_decision_turn(player_id)?;
        if !legal_moves(&self.state, player_id).can_stay || !can_stay(&self.state, self.state.player(player_id)) {
            return illegal("STAY is not legal right now");
        }

        self.state.player_mut(player_id).round.turn_status = TurnStatus::Stayed;
        self.emit(GameEvent::PlayerStayed {
            player_id: player_id.to_owned(),
        });
        self.advance_turn_from(player_id);
        self.advance_flow();

        Ok(())
    }

    fn require_decision_turn(&self, player_id: &str) -> CommandResult {
        self.require_phase(Phase::WaitingForDecision)?;
        if self.state.current_player_id.as_deref() != Some(player_id) {
            return illegal("Not your turn");
        }
        Ok(())
    }

    /// Resolves automatic game steps (dealing, forced draws, deferred effects) until a player must act.
    pub fn advance_flow(&mut self) {
        for _ in 0..MAX_AUTOMATIC_STEPS {
            let phase = self.state.phase;
            if phase.is_scoring_or_over() {
                return;
            }

            // A nested resolution may clear a forced draw; never leave the phase pointing at a draw that no longer exists...
            if phase == Phase::ForcedDraw && self.state.pending.is_none() {
                if !self.state.resolution_queue.is_empty() {
                    self.drain_resolution_queue();
                } else if self.state.initial_deal_index.is_some() {
                    self.state.phase = Phase::InitialDeal;
                } else {
                    let current = self.state.current_player_id.clone();
                    let current_playing = current.as_deref().is_some_and(|id| self.state.player(id).is_playing());
                    if self.state.mode() != super::config::Mode::Vengeance && current_playing {
                        self.state.phase = Phase::WaitingForDecision;
                    } else {
                        let from = current.unwrap_or_else(|| self.state.dealer_player_id.clone());
                        self.advance_turn_from(&from);
                    }
                }
                continue;
            }

            if self.state.pending.is_none() && !self.state.resolution_queue.is_empty() {
                self.drain_resolution_queue();
                continue;
            }

            if self.state.pending.is_none() && phase == Phase::WaitingForAction {
                if self.state.initial_deal_index.is_some() {
                    self.state.phase = Phase::InitialDeal;
                } else {
                    let from = self
                        .state
                        .current_player_id
                        .clone()
                        .unwrap_or_else(|| self.state.dealer_player_id.clone());
                    self.advance_turn_from(&from);
                }
                continue;
            }

            if matches!(
                self.state.pending,
                Some(Pending::Action(_) | Pending::Open7Reward { .. })
            ) {
                return;
            }

            if phase == Phase::WaitingForDecision
                && let Some(current) = self.state.current_player_id.clone()
                && !self.state.player(&current).is_playing()
            {
                self.advance_turn_from(&current);
                continue;
            }

            match phase {
                Phase::InitialDeal => self.deal_one_initial_card(),
                Phase::ForcedDraw => self.step_forced_draw(),
                _ => return,
            }
        }

        panic!(
            "Automatic game flow exceeded {MAX_AUTOMATIC_STEPS} steps (phase={:?}, round={}, deck={})",
            self.state.phase,
            self.state.round_number,
            self.state.draw_deck.len()
        );
    }

    fn select_player_target(&mut self, player_id: &str, target_player_id: &str) -> CommandResult {
        let Some(Pending::Action(pending)) = &mut self.state.pending else {
            return illegal("No action is awaiting a target");
        };
        if pending.source_player_id != player_id {
            return illegal("Only the source player may select the target");
        }
        if !pending.valid_target_ids.iter().any(|id| id == target_player_id) {
            return illegal(format!("Target {target_player_id} is not valid for this action"));
        }

        let (source_card_id, source_player_id, rule_id) = (
            pending.source_card_id,
            pending.source_player_id.clone(),
            pending.rule_id,
        );
        let executes_immediately = matches!(
            rule_id,
            RuleId::ClassicFreeze
                | RuleId::ClassicFlipThree
                | RuleId::ClassicSecondChance
                | RuleId::VengeanceJustOneMore
                | RuleId::VengeanceFlipFour
        ) || rule_id.category() == Category::Modifier;

        if !executes_immediately {
            pending.chosen_target_player_id = Some(target_player_id.to_owned());
        }

        self.emit(GameEvent::ActionTargetSelected {
            source_player_id: player_id.to_owned(),
            target_player_id: target_player_id.to_owned(),
            card_id: source_card_id,
        });

        if executes_immediately {
            self.state.pending = None;
            self.execute_action_on_target(&source_player_id, rule_id, source_card_id, target_player_id);
            self.advance_flow();
        }

        Ok(())
    }

    fn select_card_target(&mut self, player_id: &str, card_id: CardId) -> CommandResult {
        let Some(Pending::Action(pending)) = &self.state.pending else {
            return illegal("No action is awaiting a target");
        };
        if pending.source_player_id != player_id {
            return illegal("Only the source player may select the target");
        }
        if !pending.rule_id.is_card_targeting() {
            return illegal("This action does not accept a card target");
        }

        let mut pending = pending.clone();
        let owner = self.state.owner_of(card_id).map(|player| player.id.clone());

        if pending.rule_id == RuleId::VengeanceSwap {
            if !valid_card_ids(&self.state, &pending).is_some_and(|ids| ids.contains(&card_id)) {
                return illegal("Card is not a valid target for this swap");
            }
            if pending.chosen_actor_card_id.is_none() {
                pending.chosen_actor_card_id = Some(card_id);
                self.state.pending = Some(Pending::Action(pending));
                return Ok(());
            }
            pending.chosen_target_player_id = owner.clone();
        }

        if pending.chosen_target_player_id.is_none() {
            match owner {
                Some(owner) if pending.valid_target_ids.contains(&owner) => {
                    pending.chosen_target_player_id = Some(owner);
                }
                _ => return illegal("Card is not a valid target for this action"),
            }
        }

        let target = pending
            .chosen_target_player_id
            .clone()
            .expect("target was chosen above");
        if !self.state.player(&target).round.tableau.contains(&card_id) {
            return illegal(format!("Card {card_id} is not a valid target for this action"));
        }

        match pending.rule_id {
            RuleId::VengeanceSteal => {
                self.execute_steal(&pending.source_player_id, &target, card_id, pending.source_card_id);
                self.check_open7_after_ownership_change(&pending.source_player_id);
            }
            RuleId::VengeanceSwap => {
                let actor_card_id = pending.chosen_actor_card_id.expect("swap actor card was chosen first");
                let actor_owner = self
                    .state
                    .owner_of(actor_card_id)
                    .expect("swap actor card is in a tableau")
                    .id
                    .clone();
                self.execute_swap(&actor_owner, &target, actor_card_id, card_id, pending.source_card_id);
                // Resolve both recipients before checking for a round-ending Open 7...
                let player_ids: Vec<PlayerId> = self.state.players.iter().map(|player| player.id.clone()).collect();
                for id in player_ids {
                    self.check_open7_after_ownership_change(&id);
                }
            }
            _ => self.execute_discard_action(&target, card_id, pending.source_card_id),
        }

        self.advance_flow();

        Ok(())
    }

    fn select_open7_reward(&mut self, player_id: &str, choice: Open7Reward, target: Option<PlayerId>) -> CommandResult {
        let Some(Pending::Open7Reward { player_id: chooser }) = &self.state.pending else {
            return illegal("No Open 7 reward choice is pending");
        };
        if chooser != player_id {
            return illegal("Only the Open 7 player may choose their reward");
        }

        let mut adjustments: Vec<(PlayerId, i32)> = Vec::new();
        match choice {
            Open7Reward::Plus15 => adjustments.push((player_id.to_owned(), 15)),
            Open7Reward::Minus15 => {
                let Some(target_id) = target.as_deref().filter(|id| *id != player_id) else {
                    return illegal("MINUS_15 requires a target opponent other than yourself");
                };
                if !self.state.has_player(target_id) {
                    return illegal(format!("Unknown Open 7 penalty target: {target_id}"));
                }
                adjustments.push((target_id.to_owned(), -15));
                self.emit(GameEvent::Open7PenaltyApplied {
                    chooser_player_id: player_id.to_owned(),
                    affected_player_id: target_id.to_owned(),
                    amount: -15,
                });
            }
        }

        self.emit(GameEvent::Open7RewardSelected {
            player_id: player_id.to_owned(),
            choice,
            target_player_id: target,
        });
        self.state.pending = None;
        self.finalize_scoring(&adjustments);

        Ok(())
    }
}
