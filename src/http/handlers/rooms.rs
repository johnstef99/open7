pub mod bots;
pub mod game;
pub mod invitations;
pub mod moves;
pub mod presence;
pub mod reactions;
pub mod seat;
pub mod settings;
pub mod signals;
pub mod voice;

use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::actions::{self, rooms};
use crate::events::{LobbyUpdated, RoomUpdated};
use crate::game::{GameEvent, LegalMoves, LobbyOptions, Mode, Phase, Snapshot, legal_moves};
use crate::models::{Friendship, Room, User};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GameMode {
    Classic,
    Vengeance,
    Mixed,
}

/// The options a host picks for a room, shared by creating a room and changing its settings.
#[laravel::input]
#[validate(authenticated)]
pub struct RoomOptions {
    pub mode: GameMode,
    #[validate(min_value(50), max_value(1000))]
    pub target_score: Option<i32>,
    #[serde(default)]
    pub brutal_mode: bool,
    #[serde(default)]
    pub straight_mode: bool,
    #[serde(default)]
    pub allow_negative_scores: bool,
    #[serde(default)]
    pub open7_penalty: bool,
    /// Public rooms are listed in the lobby; private ones are joined by code or invite link.
    #[serde(default)]
    pub public: bool,
}

impl RoomOptions {
    pub fn lobby_options(&self) -> LobbyOptions {
        LobbyOptions {
            mode: match self.mode {
                GameMode::Classic => Mode::Classic,
                GameMode::Vengeance => Mode::Vengeance,
                GameMode::Mixed => Mode::Mixed,
            },
            target_score: self.target_score,
            brutal_mode: self.brutal_mode,
            straight_mode: self.straight_mode,
            mixed_allow_negative_scores: self.allow_negative_scores,
            mixed_open7_penalty: self.open7_penalty,
        }
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Rooms/Index",
        props! {
            rooms => inertia::lazy(open_rooms).live(inertia::on(&LobbyUpdated)?),
            yourRooms => listings(&rooms_of(&user).await?).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(options): Valid<RoomOptions>,
) -> laravel::Result<Redirect> {
    let room = rooms::open(&user, &options.lobby_options(), options.public).await?;

    Ok(redirect!(show, &room))
}

pub async fn show(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Page> {
    let code = room.code.clone();
    let friends: Vec<_> = User::find_many(Friendship::friend_ids(user.id).await?)
        .await?
        .into_iter()
        .map(|friend| json!({ "id": friend.id.to_string(), "name": friend.name }))
        .collect();
    let friends_in_voice: Vec<String> = actions::voice::friends_in_voice(&room, user.id)
        .await?
        .into_iter()
        .map(|peer| peer.user_id)
        .collect();

    Ok(inertia::render(
        "Rooms/Show",
        props! {
            code => &code,
            friends => friends,
            friendsInVoice => friends_in_voice,
            game => inertia::lazy(async move || RoomView::of(&room, &user).await)
                .live(inertia::on(&RoomUpdated { code: code.clone() })?),
        },
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Role {
    Player,
    Waiting,
    Spectator,
}

/// Everything one viewer sees of a room: the public table plus their own legal moves.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoomView {
    version: i64,
    you: String,
    role: Role,
    is_host: bool,
    snapshot: Snapshot,
    legal_moves: LegalMoves,
    names: HashMap<String, String>,
    waitlist: Vec<String>,
    events: Vec<GameEvent>,
    deadline_in_ms: Option<i64>,
    is_public: bool,
    starts_in_ms: Option<i64>,
    bot_plays_for_you: bool,
}

impl RoomView {
    async fn of(room: &Room, user: &User) -> laravel::Result<Self> {
        let you = user.id.to_string();
        let role = if room.seats(user) {
            Role::Player
        } else if room.is_waiting(user) {
            Role::Waiting
        } else {
            Role::Spectator
        };
        let starts_in_ms = (room.state.phase == Phase::Lobby)
            .then(|| room.starts_at.map(millis_until))
            .flatten();

        Ok(RoomView {
            version: room.version,
            legal_moves: legal_moves(&room.state, &you),
            snapshot: Snapshot::of(&room.state, !matches!(role, Role::Player)),
            is_host: room.is_hosted_by(user),
            names: rooms::names(room).await?,
            waitlist: room.waitlist.iter().map(u64::to_string).collect(),
            events: room.last_events.0.clone(),
            deadline_in_ms: room.deadline_at.map(millis_until),
            is_public: room.is_public,
            starts_in_ms,
            bot_plays_for_you: room.has_bot_playing_for(user),
            role,
            you,
        })
    }
}

fn millis_until(moment: Timestamp) -> i64 {
    moment.duration_since(laravel::now().timestamp()).as_millis().max(0) as i64
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoomListing {
    code: String,
    phase: String,
    mode: Mode,
    target_score: i32,
    round_number: u32,
    players: Vec<Seat>,
    waiting: usize,
    starts_in_ms: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seat {
    name: String,
    score: i32,
    is_bot: bool,
}

async fn open_rooms() -> laravel::Result<Vec<RoomListing>> {
    let rooms = Room::query()
        .filter(Room::is_public.eq(true))
        .order_by(Room::created_at.desc())
        .limit(50)
        .get()
        .await?;

    listings(&rooms).await
}

/// Rooms the user has a seat in, including one a bot took over while they were away, or is waiting to join.
async fn rooms_of(user: &User) -> laravel::Result<Vec<Room>> {
    Room::query()
        .filter(
            Room::state
                .path("players")
                .json_contains(json!([{ "id": user.id.to_string() }]))
                | Room::waitlist.json_contains(user.id),
        )
        .order_by(Room::updated_at.desc())
        .get()
        .await
}

async fn listings(rooms: &[Room]) -> laravel::Result<Vec<RoomListing>> {
    let user_ids: Vec<u64> = rooms.iter().flat_map(Room::user_ids).collect();
    let names: HashMap<String, String> = User::find_many(user_ids)
        .await?
        .into_iter()
        .map(|user| (user.id.to_string(), user.name))
        .collect();

    Ok(rooms
        .iter()
        .map(|room| {
            let mut bots = 0;
            let players = room
                .state
                .players
                .iter()
                .map(|player| Seat {
                    name: match names.get(&player.id) {
                        Some(name) => name.clone(),
                        None => {
                            bots += 1;
                            format!("Bot {bots}")
                        }
                    },
                    score: player.total_score,
                    is_bot: player.is_bot,
                })
                .collect();

            RoomListing {
                code: room.code.clone(),
                phase: room.state.phase.name(),
                mode: room.state.config.mode,
                target_score: room.state.config.target_score,
                round_number: room.state.round_number,
                players,
                waiting: room.waitlist.len(),
                starts_in_ms: (room.state.phase == Phase::Lobby)
                    .then(|| room.starts_at.map(millis_until))
                    .flatten(),
            }
        })
        .collect())
}
