use laravel::broadcast;
use serde::{Deserialize, Serialize};

use crate::jobs::SendPush;

/// A short message shown in the app to whoever is online, and as a push notification on subscribed devices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// Replaces an earlier notification with the same tag instead of stacking up.
    pub tag: String,
    pub url: String,
}

pub async fn send(user_ids: Vec<u64>, notice: Notice) -> laravel::Result<()> {
    if user_ids.is_empty() {
        return Ok(());
    }

    for &user_id in &user_ids {
        broadcast::private(format!("users.{user_id}"))
            .send("notice", &notice)
            .await?;
    }

    SendPush { user_ids, notice }.dispatch().await?;

    Ok(())
}
