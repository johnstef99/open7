use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Week,
    Month,
    #[default]
    All,
}

#[laravel::query]
pub struct RankingFilters {
    #[default]
    pub period: Period,
}

#[derive(Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
struct Winner {
    id: i64,
    name: String,
    wins: i64,
    games_played: i64,
}

#[derive(Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
struct HighScore {
    id: i64,
    name: String,
    final_score: i32,
    target_score: i32,
    margin: i32,
    mode: String,
}

/// Most wins, and each player's best winning margin over the target score, from games with at least two people.
pub async fn index(Query(filters): Query<RankingFilters>) -> laravel::Result<Page> {
    let since: Timestamp = match filters.period {
        Period::Week => (laravel::now() - 7.days()).timestamp(),
        Period::Month => (laravel::now() - 30.days()).timestamp(),
        Period::All => Timestamp::UNIX_EPOCH,
    };

    let winners: Vec<Winner> = db::query!(
        "SELECT u.id, u.name, count(*) FILTER (WHERE r.won) AS wins, count(*) AS games_played
         FROM game_results r
         JOIN games g ON g.id = r.game_id
         JOIN users u ON u.id = r.user_id
         WHERE g.ranked AND g.created_at >= {since}
         GROUP BY u.id, u.name
         HAVING count(*) FILTER (WHERE r.won) > 0
         ORDER BY wins DESC, games_played ASC, u.name
         LIMIT 100"
    )
    .select_as()
    .await?;

    let mut high_scores: Vec<HighScore> = db::query!(
        "SELECT DISTINCT ON (u.id) u.id, u.name, r.final_score, g.target_score,
                r.final_score - g.target_score AS margin, g.mode
         FROM game_results r
         JOIN games g ON g.id = r.game_id
         JOIN users u ON u.id = r.user_id
         WHERE r.won AND g.ranked AND g.created_at >= {since}
         ORDER BY u.id, margin DESC, r.final_score DESC, g.created_at"
    )
    .select_as()
    .await?;

    high_scores.sort_by(|a, b| b.margin.cmp(&a.margin).then_with(|| a.name.cmp(&b.name)));
    high_scores.truncate(100);

    Ok(inertia::render(
        "Rankings",
        props! {
            period => filters.period,
            winners => winners,
            highScores => high_scores,
        },
    ))
}
