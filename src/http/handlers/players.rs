use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::models::{Friendship, User, UserBlock};

#[derive(Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
struct Stats {
    games: i64,
    wins: i64,
    best_score: Option<i32>,
    average_placement: Option<f64>,
}

#[derive(Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
struct PlayedGame {
    id: i64,
    played_at: Timestamp,
    mode: String,
    target_score: i32,
    final_score: i32,
    placement: i32,
    won: bool,
    players: i64,
}

/// A player's profile: their record, recent games, and where they stand with the viewer.
pub async fn show(Authenticated(viewer): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let player: User = request.model("player").await?;
    let player_id = player.id as i64;

    let stats: Stats = db::query!(
        "SELECT count(*) AS games,
                count(*) FILTER (WHERE won) AS wins,
                max(final_score) AS best_score,
                avg(placement)::float8 AS average_placement
         FROM game_results WHERE user_id = {player_id}"
    )
    .select_one_as()
    .await?
    .or_abort(404)?;

    let recent_games: Vec<PlayedGame> = db::query!(
        "SELECT g.id, g.created_at AS played_at,
                g.mode, g.target_score, r.final_score, r.placement, r.won,
                (SELECT count(*) FROM game_results o WHERE o.game_id = g.id) AS players
         FROM game_results r JOIN games g ON g.id = r.game_id
         WHERE r.user_id = {player_id}
         ORDER BY g.created_at DESC
         LIMIT 20"
    )
    .select_as()
    .await?;

    let friendship = match Friendship::between(viewer.id, player.id).await? {
        Some(friendship) => {
            let status = if friendship.is_accepted() {
                "friends"
            } else if friendship.friend_id == viewer.id {
                "incoming"
            } else {
                "outgoing"
            };
            Some(json!({ "id": friendship.id, "status": status }))
        }
        None => None,
    };

    let block = UserBlock::query()
        .filter(UserBlock::user_id.eq(viewer.id))
        .filter(UserBlock::blocked_id.eq(player.id))
        .first()
        .await?;

    Ok(inertia::render(
        "Players/Show",
        props! {
            player => json!({
                "id": player.id.to_string(),
                "name": player.name,
                "memberSince": player.created_at,
            }),
            isYou => viewer.id == player.id,
            stats => stats,
            recentGames => recent_games,
            friendship => friendship,
            blockId => block.map(|block| block.id),
        },
    ))
}
