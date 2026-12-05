use std::collections::HashSet;

use laravel::cache;
use laravel::prelude::*;

use crate::models::{Room, User};

/// How long a browser counts as present after its last heartbeat; the room page beats every 15 seconds.
const SEEN_FOR_SECONDS: i64 = 60;
/// How long a room survives once nobody playing or waiting in it has been seen.
const ABANDONED_AFTER_MINUTES: i64 = 3;

/// Records that the user has the room open.
pub async fn mark(room: &Room, user: &User) -> laravel::Result<()> {
    cache::put(&seen_key(&room.code, user.id), true, SEEN_FOR_SECONDS.seconds()).await?;

    if room.user_ids().contains(&user.id) {
        keep_alive(room).await?;
    }

    Ok(())
}

pub async fn keep_alive(room: &Room) -> laravel::Result<()> {
    cache::put(&alive_key(&room.code), true, ABANDONED_AFTER_MINUTES.minutes()).await
}

pub async fn is_abandoned(room: &Room) -> laravel::Result<bool> {
    Ok(!cache::has(&alive_key(&room.code)).await?)
}

/// Which of the room's players and waiting users currently have it open.
pub async fn here(room: &Room) -> laravel::Result<HashSet<u64>> {
    let user_ids = room.user_ids();
    let keys: Vec<String> = user_ids.iter().map(|&id| seen_key(&room.code, id)).collect();
    let seen: Vec<Option<bool>> = cache::many(keys.iter().map(String::as_str)).await?;

    Ok(user_ids
        .into_iter()
        .zip(seen)
        .filter_map(|(id, seen)| seen.is_some().then_some(id))
        .collect())
}

fn seen_key(code: &str, user_id: u64) -> String {
    format!("rooms:{code}:seen:{user_id}")
}

fn alive_key(code: &str) -> String {
    format!("rooms:{code}:alive")
}
