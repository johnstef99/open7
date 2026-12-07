use laravel::prelude::*;

use crate::actions::rooms;
use crate::models::{GameResult, Room, User};

/// Deletes a user. Their seats go to bots so running games can finish.
pub async fn delete(user: User) -> laravel::Result<()> {
    leave_rooms(&user).await?;

    user.delete().await
}

/// Deletes a guest, unless they saved their account in the meantime.
pub async fn delete_guest(guest: User) -> laravel::Result<()> {
    let deleted = User::query()
        .filter(User::id.eq(guest.id))
        .filter(User::password.is_null())
        .delete()
        .await?;

    if deleted > 0 {
        leave_rooms(&guest).await?;
    }

    Ok(())
}

/// Deletes guests who haven't finished a game in 30 days and aren't at a table. They can't sign back in once their cookie is gone.
pub async fn prune_guests() -> laravel::Result<()> {
    let cutoff = (laravel::now() - 30.days()).timestamp();
    let guests = User::query()
        .filter(User::password.is_null())
        .filter(User::created_at.lt(cutoff))
        .get()
        .await?;

    for guest in guests {
        let played_lately = GameResult::query()
            .filter(GameResult::user_id.eq(guest.id))
            .filter(GameResult::created_at.gt(cutoff))
            .exists()
            .await?;

        // Checked per guest rather than once up front, so someone who sits down during a long run is kept...
        if !played_lately && !is_seated(&guest).await? {
            delete_guest(guest).await?;
        }
    }

    Ok(())
}

async fn is_seated(user: &User) -> laravel::Result<bool> {
    let rooms = Room::query().get().await?;

    Ok(rooms.iter().any(|room| room.user_ids().contains(&user.id)))
}

async fn leave_rooms(user: &User) -> laravel::Result<()> {
    for room in Room::query().get().await? {
        if room.user_ids().contains(&user.id) {
            rooms::leave(&room, user).await?;
        }
    }

    Ok(())
}
