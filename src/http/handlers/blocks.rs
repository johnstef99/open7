use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::voice;
use crate::models::{Friendship, User, UserBlock, UserBlockPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct NewBlock {
    #[validate(required)]
    pub user_id: u64,
}

/// Blocks a player, ending any friendship or pending request with them.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewBlock>,
) -> laravel::Result<Redirect> {
    if input.user_id == user.id {
        invalid!(user_id => "You can't block yourself.");
    }
    if User::find(input.user_id).await?.is_none() {
        invalid!(user_id => "That player doesn't exist.");
    }

    db::transaction(async |_| {
        // Two requests sent at once can leave a row each way, so clear them all.
        while let Some(friendship) = Friendship::between(user.id, input.user_id).await? {
            friendship.delete().await?;
        }
        if !UserBlock::exists(user.id, input.user_id).await? {
            create!(UserBlock {
                user_id: user.id,
                blocked_id: input.user_id,
            })
            .await?;
        }

        Ok(())
    })
    .await?;
    voice::hang_up(user.id, input.user_id).await?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let block: UserBlock = request.model("block").await?;
    user.authorize(UserBlockPolicy::delete, &block).await?;

    block.delete().await?;

    Ok(Redirect::back())
}
