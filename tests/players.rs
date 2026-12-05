use app::http::handlers::players;
use app::models::{Friendship, Game, GameResult, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn profiles_show_a_players_record_and_friendship(app: Application) -> laravel::Result<()> {
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    let game = create!(Game {
        room_code: "ABCD",
        mode: "CLASSIC",
        target_score: 200,
        variant_rules: json!({}),
        winner_id: Some(ada.id),
    })
    .await?;
    for (user, final_score, placement, won) in [(&ada, 210, 1, true), (&bob, 120, 2, false)] {
        create!(GameResult {
            game_id: game.id,
            user_id: user.id,
            final_score,
            placement,
            won,
        })
        .await?;
    }
    create!(Friendship {
        user_id: bob.id,
        friend_id: ada.id,
    })
    .await?;

    app.get(&route!(players::show, &ada)?)
        .acting_as(&bob)
        .await
        .assert_inertia()
        .component("Players/Show")
        .equals("player.name", ada.name.as_str())
        .equals("isYou", false)
        .equals("stats.games", 1)
        .equals("stats.wins", 1)
        .equals("stats.bestScore", 210)
        .equals("recentGames.0.players", 2)
        .equals("friendship.status", "outgoing");

    Ok(())
}
