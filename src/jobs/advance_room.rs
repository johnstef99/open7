use laravel::queue::{Queueable, job};

use crate::actions::rooms;
use crate::models::Room;

/// Plays the default move for a human whose turn timed out.
#[derive(Queueable)]
pub struct AdvanceRoom {
    pub room_id: u64,
    pub version: i64,
}

#[job]
impl AdvanceRoom {
    async fn handle(self) -> laravel::Result<()> {
        let Some(room) = Room::find(self.room_id).await? else {
            return Ok(());
        };
        if room.version != self.version {
            return Ok(());
        }

        rooms::advance(&room, self.version).await?;

        Ok(())
    }
}
