use std::collections::{BTreeMap, BTreeSet};

use super::cards::{Behavior, CardId, Category, RuleId};
use super::config::Mode;
use super::state::{GameState, Phase, Player, TurnStatus};

pub fn number_cards(state: &GameState, player: &Player) -> Vec<CardId> {
    player
        .round
        .tableau
        .iter()
        .copied()
        .filter(|&id| state.category(id) == Category::Number)
        .collect()
}

pub fn open7_progress(state: &GameState, player: &Player) -> usize {
    number_cards(state, player).len()
}

pub fn has_the_zero(state: &GameState, player: &Player) -> bool {
    holds(state, player, RuleId::VengeanceZero)
}

pub fn held_second_chances(state: &GameState, player: &Player) -> usize {
    player
        .round
        .tableau
        .iter()
        .filter(|&&id| state.rule(id) == RuleId::ClassicSecondChance)
        .count()
}

pub fn can_stay(state: &GameState, player: &Player) -> bool {
    player.is_playing() && !has_the_zero(state, player)
}

pub fn would_bust_from_number(state: &GameState, player: &Player, incoming: RuleId) -> bool {
    let value = incoming.number_value().expect("incoming card must be a Number card");
    let conflicting: Vec<RuleId> = number_cards(state, player)
        .into_iter()
        .map(|id| state.rule(id))
        .filter(|rule| rule.number_value() == Some(value))
        .collect();

    match conflicting.as_slice() {
        [] => false,
        [existing] => !(value == 13 && (incoming == RuleId::VengeanceLucky13 || *existing == RuleId::VengeanceLucky13)),
        _ => true,
    }
}

/// Card ids belonging to any run of at least five consecutive Number cards.
pub fn straight_card_ids(state: &GameState, player: &Player) -> BTreeSet<CardId> {
    let mut by_value: BTreeMap<i32, Vec<CardId>> = BTreeMap::new();
    for id in number_cards(state, player) {
        if let Some(value) = state.rule(id).number_value() {
            by_value.entry(value).or_default().push(id);
        }
    }

    let mut qualifying = BTreeSet::new();
    let mut run: Vec<i32> = Vec::new();
    let mut finish = |run: &mut Vec<i32>| {
        if run.len() >= 5 {
            for value in run.iter() {
                qualifying.extend(by_value[value].iter().copied());
            }
        }
        run.clear();
    };

    for &value in by_value.keys() {
        if run.last().is_some_and(|&last| value != last + 1) {
            finish(&mut run);
        }
        run.push(value);
    }
    finish(&mut run);

    qualifying
}

pub fn round_score(state: &GameState, player: &Player, open7_adjustment: i32) -> i32 {
    if player.status() == TurnStatus::Busted {
        let kept = if state.config.variant_rules.brutal_modifier_targeting {
            ordinary_score(state, player)
        } else {
            0
        };
        return kept + open7_adjustment;
    }

    let straight_bonus = state.mode() == Mode::Classic
        && state.config.variant_rules.straight_bonus
        && straight_card_ids(state, player).len() >= 5;

    let bonus = if straight_bonus { 10 } else { 0 };

    ordinary_score(state, player) + bonus + open7_adjustment
}

/// Numbers, then x2, then /2 (floored), then additive modifiers, then the optional zero clamp.
pub fn ordinary_score(state: &GameState, player: &Player) -> i32 {
    let busted = player.status() == TurnStatus::Busted;
    let scored = player.round.tableau.iter().copied().filter(|id| {
        !busted
            || player
                .round
                .busted_card_ids
                .as_ref()
                .is_some_and(|hidden| !hidden.contains(id))
    });

    let mut number_sum = 0;
    let mut has_number = false;
    let mut multiply = false;
    let mut divide = false;
    let mut additive = 0;

    for id in scored {
        match state.rule(id).behavior() {
            Behavior::Number(value) => {
                has_number = true;
                number_sum += value;
            }
            Behavior::Add(amount) => additive += amount,
            Behavior::Multiply2 => multiply = true,
            Behavior::Divide2 => divide = true,
            Behavior::Action => {}
        }
    }

    let after_multiply = if multiply { number_sum * 2 } else { number_sum };
    let after_divide = if divide {
        after_multiply.div_euclid(2)
    } else {
        after_multiply
    };
    let after_additives = after_divide + additive;
    let allow_negative = state.config.variant_rules.allow_negative_scores;
    let clamped = if allow_negative {
        after_additives
    } else {
        after_additives.max(0)
    };

    let zeroed_by_the_zero = !busted && has_the_zero(state, player) && open7_progress(state, player) < 7;
    if (!has_number && !allow_negative) || zeroed_by_the_zero {
        0
    } else {
        clamped
    }
}

/// Chance of avoiding an immediate bust, from deck composition only (never the order).
pub fn safe_next_card_percentage(state: &GameState, player: &Player) -> Option<f64> {
    if !player.is_playing() || matches!(state.phase, Phase::Lobby | Phase::RoundScoring | Phase::GameOver) {
        return None;
    }

    let pool = if state.draw_deck.is_empty() {
        &state.discard_pile
    } else {
        &state.draw_deck
    };
    if pool.is_empty() {
        return None;
    }
    if held_second_chances(state, player) > 0 {
        return Some(100.0);
    }

    let busting = pool
        .iter()
        .map(|&id| state.rule(id))
        .filter(|&rule| {
            rule.category() == Category::Number
                && rule != RuleId::VengeanceUnlucky7
                && would_bust_from_number(state, player, rule)
        })
        .count();

    Some((pool.len() - busting) as f64 / pool.len() as f64 * 100.0)
}

fn holds(state: &GameState, player: &Player, rule: RuleId) -> bool {
    player.round.tableau.iter().any(|&id| state.rule(id) == rule)
}
