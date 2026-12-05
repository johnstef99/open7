use laravel::queue::{Queueable, job};

use crate::actions::rooms;
use crate::models::Room;

/// Starts a quick match once its wait is over, with bots in the seats nobody took.
#[derive(Queueable)]
pub struct StartQuickMatch {
    pub room_id: u64,
}

#[job]
impl StartQuickMatch {
    async fn handle(self) -> laravel::Result<()> {
        if let Some(room) = Room::find(self.room_id).await? {
            rooms::kick_off(&room).await?;
        }

        Ok(())
    }
}
