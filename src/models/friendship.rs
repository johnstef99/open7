use laravel::auth::policy;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{User, UserBlock};

/// A friend request from `user_id` to `friend_id`, which becomes a friendship once accepted.
#[model]
pub struct Friendship {
    pub id: u64,
    pub user_id: u64,
    pub friend_id: u64,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "friend_id")]
    pub friend: BelongsTo<User>,
}

impl Friendship {
    pub async fn between(a: u64, b: u64) -> laravel::Result<Option<Friendship>> {
        Friendship::query()
            .filter(
                (Friendship::user_id.eq(a) & Friendship::friend_id.eq(b))
                    | (Friendship::user_id.eq(b) & Friendship::friend_id.eq(a)),
            )
            .first()
            .await
    }

    /// Accepted friends, leaving out anyone blocked either way in case a stale friendship row survived.
    pub async fn friend_ids(user_id: u64) -> laravel::Result<Vec<u64>> {
        let friendships = Friendship::query()
            .filter(Friendship::accepted_at.is_not_null())
            .filter(Friendship::user_id.eq(user_id) | Friendship::friend_id.eq(user_id))
            .get()
            .await?;
        let blocked = UserBlock::between_user_and(user_id).await?;

        Ok(friendships
            .iter()
            .map(|friendship| friendship.other(user_id))
            .filter(|id| !blocked.contains(id))
            .collect())
    }

    pub async fn are_friends(a: u64, b: u64) -> laravel::Result<bool> {
        if UserBlock::exists(a, b).await? || UserBlock::exists(b, a).await? {
            return Ok(false);
        }

        Friendship::query()
            .filter(Friendship::accepted_at.is_not_null())
            .filter(
                (Friendship::user_id.eq(a) & Friendship::friend_id.eq(b))
                    | (Friendship::user_id.eq(b) & Friendship::friend_id.eq(a)),
            )
            .exists()
            .await
    }

    pub fn is_accepted(&self) -> bool {
        self.accepted_at.is_some()
    }

    pub fn other(&self, user_id: u64) -> u64 {
        if self.user_id == user_id {
            self.friend_id
        } else {
            self.user_id
        }
    }
}

pub struct FriendshipPolicy;

#[policy]
impl FriendshipPolicy {
    /// Only the person who received a request can accept it.
    pub fn accept(user: &User, friendship: &Friendship) -> bool {
        friendship.friend_id == user.id && !friendship.is_accepted()
    }

    /// Either side can decline, cancel, or end a friendship.
    pub fn delete(user: &User, friendship: &Friendship) -> bool {
        friendship.user_id == user.id || friendship.friend_id == user.id
    }
}
