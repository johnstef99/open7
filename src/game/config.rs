use serde::{Deserialize, Serialize};

use super::cards::{RuleId, classic_deck, vengeance_deck};

pub const DEFAULT_TURN_TIMEOUT_SECONDS: u32 = 30;
pub const DEFAULT_ACTION_TIMEOUT_SECONDS: u32 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Mode {
    #[default]
    Classic,
    Vengeance,
    Mixed,
}

impl Mode {
    pub fn deck(self) -> Vec<RuleId> {
        match self {
            Mode::Classic => classic_deck(),
            Mode::Vengeance => vengeance_deck(),
            Mode::Mixed => [classic_deck(), vengeance_deck()].concat(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantRules {
    pub allow_negative_scores: bool,
    pub open7_penalty: bool,
    pub brutal_modifier_targeting: bool,
    pub straight_bonus: bool,
}

impl VariantRules {
    pub fn brutal() -> Self {
        VariantRules {
            allow_negative_scores: true,
            open7_penalty: true,
            brutal_modifier_targeting: true,
            straight_bonus: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameConfig {
    pub mode: Mode,
    pub target_score: i32,
    pub variant_rules: VariantRules,
    pub turn_timeout_seconds: Option<u32>,
    pub action_timeout_seconds: Option<u32>,
    pub auto_stay_on_timeout: bool,
}

impl GameConfig {
    pub fn new(mode: Mode) -> Self {
        GameConfig {
            mode,
            target_score: 200,
            variant_rules: VariantRules::default(),
            turn_timeout_seconds: Some(DEFAULT_TURN_TIMEOUT_SECONDS),
            action_timeout_seconds: Some(DEFAULT_ACTION_TIMEOUT_SECONDS),
            auto_stay_on_timeout: true,
        }
    }

    pub fn from_options(options: &LobbyOptions) -> Self {
        let mut config = GameConfig::new(options.mode);

        if let Some(target_score) = options.target_score {
            config.target_score = target_score;
        }

        config.variant_rules = match options.mode {
            Mode::Classic => VariantRules {
                straight_bonus: options.straight_mode,
                ..VariantRules::default()
            },
            Mode::Vengeance if options.brutal_mode => VariantRules::brutal(),
            Mode::Vengeance => VariantRules::default(),
            Mode::Mixed => VariantRules {
                allow_negative_scores: options.mixed_allow_negative_scores,
                open7_penalty: options.mixed_open7_penalty,
                ..VariantRules::default()
            },
        };

        config
    }

    pub fn errors(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let rules = &self.variant_rules;

        if self.target_score <= 0 {
            errors.push("targetScore must be a positive integer".to_owned());
        }
        if self.turn_timeout_seconds == Some(0) {
            errors.push("turnTimeoutSeconds must be null or a positive integer".to_owned());
        }
        if self.action_timeout_seconds == Some(0) {
            errors.push("actionTimeoutSeconds must be null or a positive integer".to_owned());
        }

        match self.mode {
            Mode::Classic => {
                if rules.allow_negative_scores || rules.open7_penalty || rules.brutal_modifier_targeting {
                    errors.push("Classic mode does not allow variant rules".to_owned());
                }
            }
            Mode::Vengeance => {
                if rules.straight_bonus {
                    errors.push("Vengeance mode does not support Straight Mode".to_owned());
                }
                let none = !rules.allow_negative_scores && !rules.open7_penalty && !rules.brutal_modifier_targeting;
                let all = rules.allow_negative_scores && rules.open7_penalty && rules.brutal_modifier_targeting;
                if !none && !all {
                    errors.push("Vengeance variants must be either all off or Brutal Mode (all on)".to_owned());
                }
            }
            Mode::Mixed => {
                if rules.straight_bonus {
                    errors.push("Mixed mode does not support Straight Mode".to_owned());
                }
                if rules.brutal_modifier_targeting {
                    errors.push("Mixed mode does not support brutalModifierTargeting".to_owned());
                }
            }
        }

        errors
    }
}

#[derive(Clone, Debug, Default)]
pub struct LobbyOptions {
    pub mode: Mode,
    pub target_score: Option<i32>,
    pub brutal_mode: bool,
    pub straight_mode: bool,
    pub mixed_allow_negative_scores: bool,
    pub mixed_open7_penalty: bool,
}
