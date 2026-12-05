use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::actions::rooms;
use crate::game::{Command, Open7Reward};
use crate::models::{Room, User};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Hit,
    Stay,
    Target,
    Card,
    Reward,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Reward {
    Plus15,
    Minus15,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewMove {
    pub kind: MoveKind,
    #[validate(max_length(64))]
    pub player_id: Option<String>,
    pub card_id: Option<u32>,
    pub reward: Option<Reward>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<NewMove>,
) -> laravel::Result<Redirect> {
    let command = match (input.kind, input.player_id, input.card_id, input.reward) {
        (MoveKind::Hit, ..) => Command::Hit,
        (MoveKind::Stay, ..) => Command::Stay,
        (MoveKind::Target, Some(target_player_id), ..) => Command::SelectPlayerTarget { target_player_id },
        (MoveKind::Card, _, Some(card_id), _) => Command::SelectCardTarget { card_id },
        (MoveKind::Reward, target_player_id, _, Some(reward)) => Command::SelectOpen7Reward {
            choice: match reward {
                Reward::Plus15 => Open7Reward::Plus15,
                Reward::Minus15 => Open7Reward::Minus15,
            },
            target_player_id,
        },
        _ => invalid!(kind => "This move is missing its target."),
    };

    rooms::play(&room, &user, command).await?;

    Ok(Redirect::back())
}
