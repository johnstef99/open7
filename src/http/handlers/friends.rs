use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::notifications::{self, Notice};
use crate::actions::voice;
use crate::models::{Friendship, FriendshipPolicy, User, UserBlock};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    id: String,
    name: String,
    friendship_id: u64,
}

#[derive(Serialize, db::FromRow)]
struct RecentPlayer {
    id: i64,
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct FriendRequest {
    #[validate(required)]
    pub user_id: u64,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let friendships = Friendship::query()
        .filter(Friendship::user_id.eq(user.id) | Friendship::friend_id.eq(user.id))
        .order_by(Friendship::created_at.desc())
        .get()
        .await?;
    let names: HashMap<u64, String> = User::find_many(friendships.iter().map(|friendship| friendship.other(user.id)))
        .await?
        .into_iter()
        .map(|other| (other.id, other.name))
        .collect();

    let as_friend = |friendship: &Friendship| {
        let id = friendship.other(user.id);
        Friend {
            id: id.to_string(),
            name: names.get(&id).cloned().unwrap_or_default(),
            friendship_id: friendship.id,
        }
    };
    let (accepted, pending): (Vec<&Friendship>, Vec<&Friendship>) =
        friendships.iter().partition(|friendship| friendship.is_accepted());
    let (incoming, outgoing): (Vec<&Friendship>, Vec<&Friendship>) = pending
        .into_iter()
        .partition(|friendship| friendship.friend_id == user.id);

    let mut friends: Vec<Friend> = accepted.into_iter().map(as_friend).collect();
    friends.sort_by_key(|friend| friend.name.to_lowercase());

    let blocks = UserBlock::query()
        .filter(UserBlock::user_id.eq(user.id))
        .order_by(UserBlock::created_at.desc())
        .get()
        .await?;
    let blocked_names: HashMap<u64, String> = User::find_many(blocks.iter().map(|block| block.blocked_id))
        .await?
        .into_iter()
        .map(|other| (other.id, other.name))
        .collect();
    let blocked: Vec<_> = blocks
        .iter()
        .map(|block| {
            json!({
                "id": block.blocked_id.to_string(),
                "name": blocked_names.get(&block.blocked_id),
                "blockId": block.id,
            })
        })
        .collect();

    let mut known: HashSet<u64> = friendships.iter().map(|friendship| friendship.other(user.id)).collect();
    known.extend(UserBlock::between_user_and(user.id).await?);
    let user_id = user.id as i64;
    let recent: Vec<RecentPlayer> = db::query!(
        "SELECT u.id, u.name
         FROM game_results mine
         JOIN game_results theirs ON theirs.game_id = mine.game_id AND theirs.user_id <> mine.user_id
         JOIN users u ON u.id = theirs.user_id
         WHERE mine.user_id = {user_id}
         GROUP BY u.id, u.name
         ORDER BY max(mine.created_at) DESC
         LIMIT 30"
    )
    .select_as()
    .await?;
    let recent: Vec<_> = recent
        .into_iter()
        .filter(|player| !known.contains(&(player.id as u64)))
        .map(|player| json!({ "id": player.id.to_string(), "name": player.name }))
        .collect();

    Ok(inertia::render(
        "Friends",
        props! {
            friends => friends,
            incoming => incoming.into_iter().map(as_friend).collect::<Vec<_>>(),
            outgoing => outgoing.into_iter().map(as_friend).collect::<Vec<_>>(),
            recentPlayers => recent,
            blocked => blocked,
        },
    ))
}

/// Sends a friend request, or accepts theirs if they already asked.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<FriendRequest>,
) -> laravel::Result<Redirect> {
    if input.user_id == user.id {
        invalid!(user_id => "You can't add yourself as a friend.");
    }
    let Some(other) = User::find(input.user_id).await? else {
        invalid!(user_id => "That player doesn't exist.");
    };
    if UserBlock::exists(user.id, other.id).await? {
        invalid!(user_id => "Unblock this player before adding them.");
    }
    // Someone who blocked you never hears about your request, and you aren't told they blocked you.
    if UserBlock::exists(other.id, user.id).await? {
        return Ok(Redirect::back());
    }

    match Friendship::between(user.id, other.id).await? {
        Some(mut friendship) if !friendship.is_accepted() && friendship.friend_id == user.id => {
            update!(friendship {
                accepted_at: laravel::now()
            })
            .await?;
            notify_accepted(&user, &other).await?;
        }
        Some(_) => {}
        // Requests come from people who aren't friends yet, so they only show up on the Friends page.
        None => {
            create!(Friendship {
                user_id: user.id,
                friend_id: other.id,
            })
            .await?;
        }
    }

    Ok(Redirect::back())
}

pub async fn update(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let mut friendship: Friendship = request.model("friend").await?;
    user.authorize(FriendshipPolicy::accept, &friendship).await?;

    update!(friendship {
        accepted_at: laravel::now()
    })
    .await?;
    if let Some(requester) = User::find(friendship.user_id).await? {
        notify_accepted(&user, &requester).await?;
    }

    Ok(Redirect::back())
}

/// Declines or cancels a request, or ends a friendship.
pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let friendship: Friendship = request.model("friend").await?;
    user.authorize(FriendshipPolicy::delete, &friendship).await?;

    let (accepted, pair) = (friendship.is_accepted(), (friendship.user_id, friendship.friend_id));
    friendship.delete().await?;
    if accepted {
        voice::hang_up(pair.0, pair.1).await?;
    }

    Ok(Redirect::back())
}

async fn notify_accepted(user: &User, requester: &User) -> laravel::Result<()> {
    notifications::send(
        vec![requester.id],
        Notice {
            title: "New friend".into(),
            body: format!("{} accepted your friend request.", user.name),
            tag: format!("open7-friend-{}", user.id),
            url: format!("/players/{}", user.id),
        },
    )
    .await
}
