use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::time::Duration;

use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use laravel::{broadcast, task};
use rand::Rng as _;

use crate::actions::presence;
use crate::config::bots::Bots;
use crate::events::{LobbyUpdated, RoomUpdated};
use crate::game::bots::{awaited_input, choose_bot_command, timeout_command};
use crate::game::rng::SecureRng;
use crate::game::state::MAX_PLAYERS;
use crate::game::{Command, Engine, GameConfig, GameEvent, GameState, IllegalCommand, LobbyOptions, Phase};
use crate::jobs::{AdvanceRoom, StartQuickMatch};
use crate::models::{Game, GameResult, Room, User};
use laravel::time::Timestamp;

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// Six characters from 32 make about a billion codes, so private rooms can't be found by guessing.
pub const CODE_LENGTH: usize = 6;
/// How long a quick match waits for people before bots fill the empty seats.
pub const QUICK_MATCH_WAIT_SECONDS: u64 = 30;
const QUICK_MATCH_SEATS: usize = 4;

/// A room's game being changed inside a locked transaction.
pub struct Table {
    pub version: i64,
    pub state: GameState,
    pub waitlist: Vec<u64>,
    pub is_public: bool,
    pub events: Vec<GameEvent>,
    engine: Engine,
}

impl Table {
    pub fn play(&mut self, player_id: &str, command: Command) -> Result<(), IllegalCommand> {
        let outcome = self.engine.dispatch(&self.state, player_id, command)?;
        self.state = outcome.state;
        self.events.extend(outcome.events);

        Ok(())
    }

    /// Commands the server plays for someone never fail the request; a STAY that is no longer legal becomes a HIT...
    fn play_for(&mut self, player_id: &str, command: Command) {
        let fallback = (command == Command::Stay).then_some(Command::Hit);

        if let Err(error) = self.play(player_id, command.clone()) {
            tracing::warn!(player_id, ?command, %error, "automatic command rejected");

            if let Some(fallback) = fallback
                && let Err(error) = self.play(player_id, fallback)
            {
                tracing::warn!(player_id, %error, "automatic HIT rejected");
            }
        }
    }

    fn seat_waitlist(&mut self) {
        while !self.waitlist.is_empty() && self.state.players.len() < MAX_PLAYERS {
            let user_id = self.waitlist.remove(0);
            self.play_for(&user_id.to_string(), Command::AddPlayer);
        }
    }

    fn add_bot(&mut self) -> Result<(), IllegalCommand> {
        let bot_id = format!("bot-{:08x}", rand::rng().random::<u32>());
        self.play(&bot_id, Command::AddPlayer)?;
        self.state.player_mut(&bot_id).is_bot = true;

        Ok(())
    }

    /// A bot keeps playing the seat of someone who left mid-game, so the others can finish.
    fn hand_to_bot(&mut self, player_id: &str) {
        self.state.player_mut(player_id).is_bot = true;
        self.events.push(GameEvent::BotTookOver {
            player_id: player_id.to_owned(),
        });
    }

    /// Seats a bot took over belong to people who left, so they're given up when the table returns to the lobby.
    fn release_abandoned_seats(&mut self) {
        let abandoned: Vec<String> = self
            .state
            .players
            .iter()
            .filter(|player| player.is_bot && player.id.parse::<u64>().is_ok())
            .map(|player| player.id.clone())
            .collect();

        for player_id in abandoned {
            self.play_for(&player_id, Command::Leave);
        }
    }

    /// Once the last person playing leaves, the people waiting get a fresh lobby rather than watching bots finish
    /// a game nobody can move on from.
    fn hand_to_waitlist(&mut self) {
        let Some(&host) = self.waitlist.first() else {
            return;
        };
        if self.state.players.iter().any(|player| !player.is_bot) {
            return;
        }

        let host = host.to_string();
        self.waitlist.remove(0);
        self.state = GameState::lobby(host.clone(), self.state.config.clone());
        self.events.push(GameEvent::LobbyReset { by_player_id: host });
        self.seat_waitlist();
    }

    fn make_host(&mut self, player_id: &str) {
        if self.state.host_player_id == player_id {
            return;
        }

        self.state.host_player_id = player_id.to_owned();
        if self.state.phase == Phase::Lobby {
            self.state.dealer_player_id = player_id.to_owned();
        }
        self.events.push(GameEvent::HostChanged {
            player_id: player_id.to_owned(),
        });
    }

    fn keep_a_human_host(&mut self) {
        if !self.state.player_is_bot(&self.state.host_player_id) {
            return;
        }

        if let Some(human) = self.state.players.iter().find(|player| !player.is_bot) {
            self.make_host(&human.id.clone());
        }
    }

    /// Hands the host role and absent players' seats to whoever is still here, as long as someone is.
    fn settle_absent(&mut self, here: &HashSet<u64>) {
        let is_here = |player_id: &str| player_id.parse().is_ok_and(|id| here.contains(&id));
        self.waitlist.retain(|id| here.contains(id));

        let humans: Vec<String> = self
            .state
            .players
            .iter()
            .filter(|player| !player.is_bot)
            .map(|player| player.id.clone())
            .collect();
        let Some(present) = humans.iter().find(|id| is_here(id)) else {
            return;
        };

        if !is_here(&self.state.host_player_id) {
            self.make_host(&present.clone());
        }

        for player_id in humans.iter().filter(|id| !is_here(id)) {
            if self.state.phase == Phase::Lobby {
                self.play_for(player_id, Command::Leave);
            } else if self.state.phase != Phase::GameOver {
                self.hand_to_bot(player_id);
            }
        }
    }
}

pub async fn open(host: &User, options: &LobbyOptions, is_public: bool) -> laravel::Result<Room> {
    create_room(host, options, is_public, None).await
}

/// Seats the user in the public quick match that starts soonest, or opens a new one that starts on its own.
pub async fn quick_match(user: &User) -> laravel::Result<Room> {
    let waiting = Room::query()
        .filter(Room::is_public.eq(true))
        .filter(Room::starts_at.gt(laravel::now()))
        .order_by(Room::starts_at.asc())
        .limit(20)
        .get()
        .await?;

    for room in waiting {
        if room.seats(user) {
            return Ok(room);
        }
        if room.state.phase != Phase::Lobby || room.state.players.len() >= MAX_PLAYERS {
            continue;
        }

        match join(&room, user).await {
            Ok(room) if room.seats(user) => return Ok(room),
            Ok(_) => continue,
            Err(error) if error.is::<InvalidInput>() => continue,
            Err(error) => return Err(error),
        }
    }

    let delay = Duration::from_secs(QUICK_MATCH_WAIT_SECONDS);
    let starts_at = (laravel::now() + delay).timestamp();
    let room = create_room(user, &LobbyOptions::default(), true, Some(starts_at)).await?;

    StartQuickMatch { room_id: room.id }.dispatch().delay(delay).await?;

    Ok(room)
}

/// Fills a quick match's empty seats with bots and deals, unless the host already started it.
pub async fn kick_off(room: &Room) -> laravel::Result<Room> {
    change(room, |table| {
        if table.state.phase != Phase::Lobby {
            return Ok(());
        }
        while table.state.players.len() < QUICK_MATCH_SEATS {
            table.add_bot()?;
        }

        let host = table.state.host_player_id.clone();
        table.play(&host, Command::StartGame)
    })
    .await
}

async fn create_room(
    host: &User,
    options: &LobbyOptions,
    is_public: bool,
    starts_at: Option<Timestamp>,
) -> laravel::Result<Room> {
    let state = Json(GameState::lobby(host.id.to_string(), GameConfig::from_options(options)));

    for _ in 0..100 {
        let code = random_code();
        if Room::query().filter(Room::code.eq(&code)).exists().await? {
            continue;
        }

        let room = create!(Room {
            code,
            state,
            is_public,
            starts_at
        })
        .await?;
        presence::mark(&room, host).await?;
        if is_public {
            LobbyUpdated.dispatch().await?;
        }

        return Ok(room);
    }

    Err(laravel::Error::msg("Unable to allocate a unique room code"))
}

/// Takes a seat in the lobby, takes back a seat a bot was playing, or joins the waitlist mid-game.
pub async fn join(room: &Room, user: &User) -> laravel::Result<Room> {
    let room = change(room, |table| {
        let player_id = user.id.to_string();
        if table.state.player_is_bot(&player_id) {
            table.state.player_mut(&player_id).is_bot = false;
            table.events.push(GameEvent::PlayerReturned { player_id });
            return Ok(());
        }
        if table.state.has_player(&player_id) || table.waitlist.contains(&user.id) {
            return Ok(());
        }

        if table.state.phase == Phase::Lobby {
            return table.play(&player_id, Command::AddPlayer);
        }
        if table.state.players.len() + table.waitlist.len() >= MAX_PLAYERS {
            return Err(IllegalCommand("Room is full".into()));
        }

        table.waitlist.push(user.id);
        Ok(())
    })
    .await?;
    presence::mark(&room, user).await?;

    Ok(room)
}

/// Leaving a lobby gives up the seat, while a bot finishes a game the user leaves. The last person out closes the room.
pub async fn leave(room: &Room, user: &User) -> laravel::Result<()> {
    let player_id = user.id.to_string();

    let room = change(room, |table| {
        if let Some(index) = table.waitlist.iter().position(|&id| id == user.id) {
            table.waitlist.remove(index);
            return Ok(());
        }
        if !table.state.is_seated_human(&player_id) {
            return Ok(());
        }

        match table.state.phase {
            Phase::Lobby => table.play(&player_id, Command::Leave),
            Phase::GameOver => {
                table.state.player_mut(&player_id).is_bot = true;
                table.events.push(GameEvent::PlayerLeft { player_id });
                table.hand_to_waitlist();
                Ok(())
            }
            _ => {
                table.hand_to_bot(&player_id);
                table.hand_to_waitlist();
                Ok(())
            }
        }
    })
    .await?;

    let nobody_left = room.state.players.iter().all(|player| player.is_bot) && room.waitlist.is_empty();
    if nobody_left {
        close(&room).await?;
    }

    Ok(())
}

pub async fn add_bot(room: &Room, host: &User) -> laravel::Result<Room> {
    change(room, |table| {
        require_bot_management(&table.state, host)?;
        table.add_bot()
    })
    .await
}

pub async fn remove_bot(room: &Room, host: &User, bot_id: &str) -> laravel::Result<Room> {
    change(room, |table| {
        require_bot_management(&table.state, host)?;
        if !table.state.player_is_bot(bot_id) {
            return Err(IllegalCommand("Unknown bot".into()));
        }

        table.play(bot_id, Command::Leave)
    })
    .await
}

pub async fn configure(room: &Room, host: &User, options: &LobbyOptions, is_public: bool) -> laravel::Result<Room> {
    let config = GameConfig::from_options(options);

    change(room, |table| {
        table.play(&host.id.to_string(), Command::SetConfig { config })?;
        table.is_public = is_public;

        Ok(())
    })
    .await
}

/// Starts the first game from the lobby, or a rematch that seats everyone waiting.
pub async fn start(room: &Room, host: &User) -> laravel::Result<Room> {
    change(room, |table| {
        let player_id = host.id.to_string();
        if table.state.phase != Phase::GameOver {
            return table.play(&player_id, Command::StartGame);
        }

        table.play(&player_id, Command::ResetToLobby)?;
        table.release_abandoned_seats();
        table.seat_waitlist();
        table.play(&player_id, Command::StartGame)
    })
    .await
}

pub async fn reset(room: &Room, host: &User) -> laravel::Result<Room> {
    change(room, |table| {
        table.play(&host.id.to_string(), Command::ResetToLobby)?;
        table.release_abandoned_seats();
        table.seat_waitlist();
        Ok(())
    })
    .await
}

pub async fn play(room: &Room, user: &User, command: Command) -> laravel::Result<Room> {
    change(room, |table| table.play(&user.id.to_string(), command)).await
}

/// Plays the bot's turn or the timed-out human's default move, unless someone already moved since then.
pub async fn advance(room: &Room, version: i64) -> laravel::Result<Room> {
    apply_change(room, Mover::Server, |table| {
        if table.version != version {
            return Ok(());
        }
        let Some(input) = awaited_input(&table.state) else {
            return Ok(());
        };

        let command = if table.state.player_is_bot(&input.player_id) {
            choose_bot_command(&mut table.state, &input.player_id, &mut SecureRng)
        } else {
            timeout_command(&table.state).map(|(_, command)| command)
        };

        if let Some(command) = command {
            table.play_for(&input.player_id, command);
        }

        Ok(())
    })
    .await
}

pub async fn close(room: &Room) -> laravel::Result<()> {
    room.clone().delete().await?;

    RoomUpdated {
        code: room.code.clone(),
    }
    .dispatch()
    .await?;
    LobbyUpdated.dispatch().await?;

    Ok(())
}

/// Closes rooms everyone has left, and hands the seats and host role of people who went away to those still here.
pub async fn sweep() -> laravel::Result<()> {
    for room in Room::query().get().await? {
        if presence::is_abandoned(&room).await? {
            close(&room).await?;
            continue;
        }

        let here = presence::here(&room).await?;
        let room = change(&room, |table| {
            table.settle_absent(&here);
            Ok(())
        })
        .await?;

        // A bot's pending turn is lost if the server restarts while it thinks, so pick it back up.
        let bot_is_stuck = room.updated_at < (laravel::now() - 10.seconds()).timestamp()
            && awaited_input(&room.state).is_some_and(|input| room.state.player_is_bot(&input.player_id));
        if bot_is_stuck {
            advance(&room, room.version).await?;
        }
    }

    Ok(())
}

/// Display names for everyone in a room, with bots numbered in seat order.
pub async fn names(room: &Room) -> laravel::Result<HashMap<String, String>> {
    let users = User::find_many(room.user_ids()).await?;
    let mut names: HashMap<String, String> = users.into_iter().map(|user| (user.id.to_string(), user.name)).collect();

    let bots = room
        .state
        .players
        .iter()
        .filter(|player| player.id.parse::<u64>().is_err());
    for (index, bot) in bots.enumerate() {
        names.insert(bot.id.clone(), format!("Bot {}", index + 1));
    }

    Ok(names)
}

/// Applies a change to the locked room, then saves it, schedules whoever plays next, and tells every viewer.
async fn change(room: &Room, apply: impl FnOnce(&mut Table) -> Result<(), IllegalCommand>) -> laravel::Result<Room> {
    apply_change(room, Mover::Browser, apply).await
}

/// Who made a change, which decides whether a browser already has the new state.
#[derive(Clone, Copy, PartialEq)]
enum Mover {
    /// A browser's own request, whose response carries the new state.
    Browser,
    /// A bot or a timeout. Bot turns run inside the request that woke them, which would otherwise leave that tab out.
    Server,
}

async fn apply_change(
    room: &Room,
    mover: Mover,
    apply: impl FnOnce(&mut Table) -> Result<(), IllegalCommand>,
) -> laravel::Result<Room> {
    let (room, next, lobby_changed) = db::transaction(async |_| {
        let mut room = Room::query()
            .filter(Room::id.eq(room.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        let mut table = Table {
            version: room.version,
            state: room.state.0.clone(),
            waitlist: room.waitlist.0.clone(),
            is_public: room.is_public,
            events: Vec::new(),
            engine: Engine::secure(),
        };

        apply(&mut table).map_err(|IllegalCommand(message)| InvalidInput::new().with("move", message))?;
        table.keep_a_human_host();

        if table.state == room.state.0 && table.waitlist == room.waitlist.0 && table.is_public == room.is_public {
            return Ok((room, None, false));
        }

        let lobby_changed = (room.is_public || table.is_public)
            && summary(&room.state, &room.waitlist, room.is_public)
                != summary(&table.state, &table.waitlist, table.is_public);
        if room.state.phase != Phase::GameOver && table.state.phase == Phase::GameOver {
            record_results(&room.code, &table.state).await?;
        }

        let next = match (schedule(&table.state), room.deadline_at) {
            // Someone joining the waitlist leaves the game as it was, so the turn keeps its clock.
            (Next::Timeout { .. }, Some(deadline_at)) if table.state == room.state.0 => Next::Timeout {
                delay: Duration::try_from(deadline_at.duration_since(laravel::now().timestamp())).unwrap_or_default(),
                deadline_at,
            },
            (next, _) => next,
        };
        let deadline_at = match next {
            Next::Timeout { deadline_at, .. } => Some(deadline_at),
            _ => None,
        };
        let version = room.version + 1;
        let state = Json(table.state);
        let last_events = Json(table.events);
        let waitlist = Json(table.waitlist);
        let is_public = table.is_public;
        update!(room {
            state,
            version,
            last_events,
            waitlist,
            is_public,
            deadline_at
        })
        .await?;

        if let Next::Timeout { delay, .. } = next {
            AdvanceRoom {
                room_id: room.id,
                version,
            }
            .dispatch()
            .delay(delay)
            .await?;
        }

        Ok((room, Some(next), lobby_changed))
    })
    .await?;

    // The browser that made the change gets the new state in its response...
    if next.is_some() {
        let update = broadcast::event(RoomUpdated {
            code: room.code.clone(),
        });
        match mover {
            Mover::Browser => update.to_others().await?,
            Mover::Server => update.await?,
        }
    }
    if lobby_changed {
        LobbyUpdated.dispatch().await?;
    }
    if next == Some(Next::Bot) {
        play_bot_turn(room.clone(), room.version).await?;
    }

    Ok(room)
}

/// Bots move in this process after a short pause rather than through the queue, so their pace doesn't depend on
/// how often a queue worker polls.
async fn play_bot_turn(room: Room, version: i64) -> laravel::Result<()> {
    let pause = laravel::config().section::<Bots>().thinking_ms;
    if pause == 0 {
        return advance_again(&room, version).await.map(drop);
    }

    task::background(async move {
        task::sleep((pause as i64).milliseconds()).await;
        advance_again(&room, version).await.map(drop)
    })
}

/// `advance` reaches itself again through `change` and `play_bot_turn`. Naming the boxed future's type as `Send` breaks
/// that cycle, which stable Rust can't otherwise prove `Send`.
fn advance_again(room: &Room, version: i64) -> Pin<Box<dyn Future<Output = laravel::Result<Room>> + Send + '_>> {
    Box::pin(advance(room, version))
}

/// What the server does next without anyone clicking.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    Bot,
    Timeout { delay: Duration, deadline_at: Timestamp },
    Wait,
}

fn schedule(state: &GameState) -> Next {
    let Some(input) = awaited_input(state) else {
        return Next::Wait;
    };

    if state.player_is_bot(&input.player_id) {
        return Next::Bot;
    }

    match input.timeout_seconds {
        Some(seconds) => {
            let delay = Duration::from_secs(seconds.into());
            Next::Timeout {
                delay,
                deadline_at: (laravel::now() + delay).timestamp(),
            }
        }
        None => Next::Wait,
    }
}

/// What the lobby list shows about a room.
fn summary(state: &GameState, waitlist: &[u64], is_public: bool) -> (bool, Phase, u32, Vec<(String, bool)>, usize) {
    let players = state
        .players
        .iter()
        .map(|player| (player.id.clone(), player.is_bot))
        .collect();

    (is_public, state.phase, state.round_number, players, waitlist.len())
}

async fn record_results(room_code: &str, state: &GameState) -> laravel::Result<()> {
    let winner = state.winner().map(|player| player.id.clone());
    let config = &state.config;
    let humans = state
        .players
        .iter()
        .filter(|player| player.id.parse::<u64>().is_ok())
        .count();

    // Seats of deleted accounts stay with the bots that finished them, but have no one left to record...
    let ids = state.players.iter().filter_map(|player| player.id.parse::<u64>().ok());
    let remaining: HashSet<u64> = User::find_many(ids).await?.into_iter().map(|user| user.id).collect();

    let game = create!(Game {
        room_code,
        // Games against bots alone stay on profiles but not in the rankings, so wins can't be farmed.
        ranked: humans >= 2,
        mode: serde_json::to_value(config.mode)?.as_str().unwrap_or_default(),
        target_score: config.target_score,
        variant_rules: serde_json::to_value(config.variant_rules)?,
        winner_id: winner
            .as_deref()
            .and_then(|id| id.parse::<u64>().ok())
            .filter(|id| remaining.contains(id)),
    })
    .await?;

    let mut standings: Vec<_> = state.players.iter().collect();
    standings.sort_by_key(|player| std::cmp::Reverse(player.total_score));

    for (index, player) in standings.into_iter().enumerate() {
        let Some(user_id) = player.id.parse::<u64>().ok().filter(|id| remaining.contains(id)) else {
            continue;
        };

        create!(GameResult {
            game_id: game.id,
            user_id,
            final_score: player.total_score,
            placement: index as i32 + 1,
            won: winner.as_deref() == Some(player.id.as_str()),
        })
        .await?;
    }

    Ok(())
}

fn require_bot_management(state: &GameState, user: &User) -> Result<(), IllegalCommand> {
    if state.host_player_id != user.id.to_string() {
        return Err(IllegalCommand("Only the host can manage bots".into()));
    }
    if state.phase != Phase::Lobby {
        return Err(IllegalCommand("Bots can only be changed in the lobby".into()));
    }

    Ok(())
}

fn random_code() -> String {
    let mut rng = rand::rng();

    (0..CODE_LENGTH)
        .map(|_| CODE_ALPHABET[rng.random_range(0..CODE_ALPHABET.len())] as char)
        .collect()
}
