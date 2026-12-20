//! The Open 7 rules engine for the browser, so games against bots and pass-and-play games run without the server.
//!
//! The page sends one JSON request to `call` and reads back one JSON response. The engine stays stateless: the page
//! keeps the game state and hands it back with every request, which also lets it save a game between visits.

#[path = "../../src/game/mod.rs"]
pub mod game;

use serde::Deserialize;
use serde_json::{Value, json};

use game::bots::{awaited_input, choose_bot_command};
use game::rng::SecureRng;
use game::{Command, Engine, GameConfig, GameState, IllegalCommand, LobbyOptions, Mode, Snapshot, legal_moves};

/// The same choices as the lobby's room form.
#[derive(Deserialize)]
struct Options {
    mode: Mode,
    target_score: Option<i32>,
    #[serde(default)]
    brutal_mode: bool,
    #[serde(default)]
    straight_mode: bool,
    #[serde(default)]
    allow_negative_scores: bool,
    #[serde(default)]
    open7_penalty: bool,
}

impl Options {
    /// Nobody is waiting on a clock at a local table, so turns have no time limit.
    fn config(&self) -> GameConfig {
        GameConfig {
            turn_timeout_seconds: None,
            action_timeout_seconds: None,
            auto_stay_on_timeout: false,
            ..GameConfig::from_options(&LobbyOptions {
                mode: self.mode,
                target_score: self.target_score,
                brutal_mode: self.brutal_mode,
                straight_mode: self.straight_mode,
                mixed_allow_negative_scores: self.allow_negative_scores,
                mixed_open7_penalty: self.open7_penalty,
            })
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seat {
    id: String,
    is_bot: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Request {
    /// Seats everyone and deals the first round. The first seat hosts.
    NewGame { options: Options, seats: Vec<Seat> },
    Play {
        state: GameState,
        player_id: String,
        command: Command,
    },
    /// Plays the move of the bot the game is waiting on.
    Bot { state: GameState },
    /// What the table shows a viewer: the public snapshot, their legal moves, and who the game is waiting on.
    View { state: GameState, viewer: String },
}

fn respond(request: Request) -> Result<Value, IllegalCommand> {
    let mut engine = Engine::secure();

    match request {
        Request::NewGame { options, seats } => {
            let host = seats
                .first()
                .ok_or_else(|| IllegalCommand("A game needs players".into()))?;
            let mut state = GameState::lobby(host.id.clone(), options.config());
            for seat in &seats[1..] {
                state = engine.dispatch(&state, &seat.id, Command::AddPlayer)?.state;
            }
            for seat in seats.iter().filter(|seat| seat.is_bot) {
                state.player_mut(&seat.id).is_bot = true;
            }

            let outcome = engine.dispatch(&state, &host.id, Command::StartGame)?;
            Ok(json!({ "state": outcome.state, "events": outcome.events }))
        }
        Request::Play {
            state,
            player_id,
            command,
        } => {
            let outcome = engine.dispatch(&state, &player_id, command)?;
            Ok(json!({ "state": outcome.state, "events": outcome.events }))
        }
        Request::Bot { mut state } => {
            let bot = awaited_input(&state)
                .map(|input| input.player_id)
                .filter(|id| state.player_is_bot(id))
                .ok_or_else(|| IllegalCommand("No bot is up".into()))?;
            let command = choose_bot_command(&mut state, &bot, &mut SecureRng)
                .ok_or_else(|| IllegalCommand("The bot has no move".into()))?;

            // Like the server, a STAY that is no longer legal becomes a HIT, so a bot never stalls the game.
            let outcome = match engine.dispatch(&state, &bot, command.clone()) {
                Err(_) if command == Command::Stay => engine.dispatch(&state, &bot, Command::Hit)?,
                outcome => outcome?,
            };
            Ok(json!({ "state": outcome.state, "events": outcome.events }))
        }
        Request::View { state, viewer } => {
            let awaiting = awaited_input(&state)
                .map(|input| json!({ "playerId": input.player_id, "isBot": state.player_is_bot(&input.player_id) }));

            Ok(json!({
                "snapshot": Snapshot::of(&state, false),
                "legalMoves": legal_moves(&state, &viewer),
                "awaiting": awaiting,
            }))
        }
    }
}

fn handle(input: &[u8]) -> String {
    let response = match serde_json::from_slice(input) {
        Ok(request) => respond(request).unwrap_or_else(|IllegalCommand(message)| json!({ "error": message })),
        Err(error) => json!({ "error": format!("Bad request: {error}") }),
    };

    response.to_string()
}

/// Reserves `len` bytes for the page to write a request into.
#[unsafe(no_mangle)]
pub extern "C" fn allocate(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Frees a request or a response once the page is done with it.
///
/// # Safety
///
/// `ptr` and `len` must describe a buffer from `allocate` or `call` that has not been freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

/// Answers the JSON request in the buffer, returning the response's address in the high 32 bits and its length in
/// the low 32 bits.
///
/// # Safety
///
/// `ptr` and `len` must describe a buffer from `allocate` holding the request. The caller still frees it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(ptr: *const u8, len: usize) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(ptr, len) };
    let output = handle(input).into_bytes().into_boxed_slice();
    let len = output.len();
    let ptr = Box::into_raw(output).cast::<u8>();

    ((ptr as u64) << 32) | len as u64
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Fills the buffer from the page's `crypto.getRandomValues`.
    fn fill_random(ptr: *mut u8, len: usize);
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom::Error> {
    unsafe { fill_random(dest, len) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: Value) -> Value {
        serde_json::from_str(&handle(request.to_string().as_bytes())).unwrap()
    }

    #[test]
    fn bots_play_a_game_to_the_end() {
        let mut state = ask(json!({
            "op": "newGame",
            "options": { "mode": "MIXED", "target_score": 100, "public": false },
            "seats": [{ "id": "p1", "isBot": false }, { "id": "bot-1", "isBot": true }, { "id": "bot-2", "isBot": true }],
        }))["state"]
            .take();
        assert!(state["config"]["turnTimeoutSeconds"].is_null());

        // The person at the table hands their own turns to a bot, so the game can run unattended.
        state["players"][0]["isBot"] = json!(true);
        for _ in 0..2_000 {
            if state["phase"] == "GAME_OVER" {
                return;
            }
            let view = ask(json!({ "op": "view", "state": state, "viewer": "p1" }));
            let request = if view["awaiting"]["isBot"] == true {
                json!({ "op": "bot", "state": state })
            } else {
                json!({ "op": "play", "state": state, "playerId": "p1", "command": { "type": "START_NEXT_ROUND" } })
            };
            state = ask(request)["state"].take();
        }
        panic!("the game never ended");
    }

    #[test]
    fn illegal_moves_come_back_as_errors() {
        let state = ask(json!({
            "op": "newGame",
            "options": { "mode": "CLASSIC" },
            "seats": [{ "id": "p1", "isBot": false }, { "id": "p2", "isBot": false }],
        }))["state"]
            .take();
        let waiting = if state["currentPlayerId"] == "p1" { "p2" } else { "p1" };

        let response = ask(json!({ "op": "play", "state": state, "playerId": waiting, "command": { "type": "HIT" } }));

        assert!(response["error"].is_string());
        assert!(ask(json!({ "op": "newGame", "options": { "mode": "CLASSIC" }, "seats": [] }))["error"].is_string());
    }
}
