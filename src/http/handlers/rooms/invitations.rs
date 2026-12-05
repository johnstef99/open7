use laravel::inertia;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::notifications::{self, Notice};
use crate::models::{Friendship, Room, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Invitation {
    /// One friend to invite, or every friend when left out.
    pub friend_id: Option<u64>,
}

/// Invites friends to the room. Notifications only ever go to friends, so nobody gets messages from strangers.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<Invitation>,
) -> laravel::Result<Redirect> {
    if !room.user_ids().contains(&user.id) {
        invalid!(invitation => "Join the room before inviting friends.");
    }

    let friends = Friendship::friend_ids(user.id).await?;
    let (recipients, key, limit) = match input.friend_id {
        Some(friend_id) if friends.contains(&friend_id) => (
            vec![friend_id],
            format!("invite:{}:{friend_id}", user.id),
            Limit::per(1, 1.minute()),
        ),
        Some(_) => invalid!(invitation => "You can only invite your friends."),
        None => (friends, format!("invite:{}:all", user.id), Limit::per(1, 5.minutes())),
    };

    if recipients.is_empty() {
        invalid!(invitation => "Add some friends first, then you can invite them.");
    }
    if rate_limit::attempt(&key, limit).await?.is_err() {
        invalid!(invitation => "You just sent that invite. Give them a moment.");
    }

    notifications::send(
        recipients,
        Notice {
            title: "Come play Open7".into(),
            body: format!("{} invited you to room {}.", user.name, room.code),
            tag: format!("open7-room-{}", room.code),
            url: format!("/rooms/{}", room.code),
        },
    )
    .await?;

    inertia::flash("status", "Invite sent.")?;

    Ok(Redirect::back())
}
