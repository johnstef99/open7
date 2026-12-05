use laravel::auth::policy;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

/// `user_id` doesn't want to hear from `blocked_id`: no friend requests, and no friendship.
#[model]
pub struct UserBlock {
    pub id: u64,
    pub user_id: u64,
    pub blocked_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "blocked_id")]
    pub blocked: BelongsTo<User>,
}

impl UserBlock {
    pub async fn exists(user_id: u64, blocked_id: u64) -> laravel::Result<bool> {
        UserBlock::query()
            .filter(UserBlock::user_id.eq(user_id))
            .filter(UserBlock::blocked_id.eq(blocked_id))
            .exists()
            .await
    }

    /// Everyone the user blocked or was blocked by.
    pub async fn between_user_and(user_id: u64) -> laravel::Result<Vec<u64>> {
        let blocks = UserBlock::query()
            .filter(UserBlock::user_id.eq(user_id) | UserBlock::blocked_id.eq(user_id))
            .get()
            .await?;

        Ok(blocks
            .iter()
            .map(|block| {
                if block.user_id == user_id {
                    block.blocked_id
                } else {
                    block.user_id
                }
            })
            .collect())
    }
}

pub struct UserBlockPolicy;

#[policy]
impl UserBlockPolicy {
    pub fn delete(user: &User, block: &UserBlock) -> bool {
        block.user_id == user.id
    }
}
