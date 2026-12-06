use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, Mac};
use laravel::prelude::*;
use laravel::{broadcast, cache};
use serde::Serialize;
use serde_json::{Value, json};
use sha1::Sha1;

use crate::config::services::Voice;
use crate::models::{Friendship, Room, User};

/// How long someone stays in voice after their last heartbeat; the room page beats every 15 seconds.
const IN_VOICE_FOR_SECONDS: i64 = 45;
/// TURN credentials outlast any call, so nobody gets cut off mid-game.
const TURN_CREDENTIALS_FOR_SECONDS: i64 = 24 * 60 * 60;
const PUBLIC_STUN: &str = "stun:stun.cloudflare.com:3478";

/// One browser tab in a room's voice chat. A user talks from one tab at a time.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub user_id: String,
    pub peer: String,
}

/// Puts the tab in the room's voice chat, and returns the friends it should call.
pub async fn join(room: &Room, user: &User, peer: &str) -> laravel::Result<Vec<Peer>> {
    let previous = tab(room, user.id).await?;
    cache::put(&key(&room.code, user.id), peer, IN_VOICE_FOR_SECONDS.seconds()).await?;

    if let Some(previous) = previous.filter(|previous| previous != peer) {
        broadcast::private(format!("users.{}", user.id))
            .send_now("voice-replaced", json!({ "room": room.code, "peer": previous }))
            .await?;
    }
    announce(room, user.id, true).await?;

    friends_in_voice(room, user.id).await
}

/// Keeps the tab in voice, unless another tab took over.
pub async fn stay(room: &Room, user: &User, peer: &str) -> laravel::Result<bool> {
    match tab(room, user.id).await? {
        Some(current) if current != peer => Ok(false),
        _ => {
            cache::put(&key(&room.code, user.id), peer, IN_VOICE_FOR_SECONDS.seconds()).await?;
            Ok(true)
        }
    }
}

pub async fn leave(room: &Room, user: &User, peer: &str) -> laravel::Result<()> {
    if tab(room, user.id).await?.as_deref() != Some(peer) {
        return Ok(());
    }

    cache::forget(&key(&room.code, user.id)).await?;
    announce(room, user.id, false).await
}

/// Ends any call between two players who stopped being friends, in every room, without waiting for a heartbeat.
pub async fn hang_up(a: u64, b: u64) -> laravel::Result<()> {
    for (user, other) in [(a, b), (b, a)] {
        broadcast::private(format!("users.{user}"))
            .send_now("voice-hangup", json!({ "userId": other.to_string() }))
            .await?;
    }

    Ok(())
}

pub async fn is_talking_from(room: &Room, user_id: u64, peer: &str) -> laravel::Result<bool> {
    Ok(tab(room, user_id).await?.as_deref() == Some(peer))
}

/// Voice only ever connects friends, so strangers in a public room can't hear each other.
pub async fn friends_in_voice(room: &Room, user_id: u64) -> laravel::Result<Vec<Peer>> {
    let friend_ids = Friendship::friend_ids(user_id).await?;
    let keys: Vec<String> = friend_ids.iter().map(|&id| key(&room.code, id)).collect();
    let tabs: Vec<Option<String>> = cache::many(keys.iter().map(String::as_str)).await?;

    Ok(friend_ids
        .into_iter()
        .zip(tabs)
        .filter_map(|(id, tab)| {
            tab.map(|peer| Peer {
                user_id: id.to_string(),
                peer,
            })
        })
        .collect())
}

/// The STUN and TURN servers a browser uses to reach its friends, with TURN credentials of its own.
pub fn ice_servers(config: &Voice, user: &User) -> Vec<Value> {
    let mut servers = match config
        .ice_servers
        .as_deref()
        .filter(|servers| !servers.trim().is_empty())
    {
        Some(servers) => parse_list(servers, "VOICE_ICE_SERVERS"),
        None => vec![json!({ "urls": PUBLIC_STUN })],
    };

    if let (Some(urls), Some(secret)) = (config.turn_urls.as_deref(), config.turn_secret.as_deref()) {
        let urls = parse_list(urls, "VOICE_TURN_URLS");
        if !urls.is_empty() && !secret.is_empty() {
            servers.push(turn_server(urls, secret, user.id));
        }
    }

    servers
}

/// coturn's REST credentials: the username carries its expiry, and the password signs the username...
fn turn_server(urls: Vec<Value>, secret: &str, user_id: u64) -> Value {
    let expires = laravel::now().timestamp().as_second() + TURN_CREDENTIALS_FOR_SECONDS;
    let username = format!("{expires}:{user_id}");
    let mut mac = Hmac::<Sha1>::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(username.as_bytes());

    json!({
        "urls": urls,
        "username": username,
        "credential": BASE64.encode(mac.finalize().into_bytes()),
    })
}

fn parse_list(json: &str, name: &str) -> Vec<Value> {
    serde_json::from_str(json).unwrap_or_else(|error| {
        tracing::warn!("{name} is not a JSON array, so it was ignored: {error}");
        Vec::new()
    })
}

/// Everyone in the room may see who's in voice; only friends ever connect.
async fn announce(room: &Room, user_id: u64, in_voice: bool) -> laravel::Result<()> {
    broadcast::presence(format!("rooms.{}", room.code))
        .send_now("voice", json!({ "userId": user_id.to_string(), "inVoice": in_voice }))
        .await
}

async fn tab(room: &Room, user_id: u64) -> laravel::Result<Option<String>> {
    cache::get(&key(&room.code, user_id)).await
}

fn key(code: &str, user_id: u64) -> String {
    format!("rooms:{code}:voice:{user_id}")
}
