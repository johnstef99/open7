use app::actions::rooms;
use app::game::LobbyOptions;
use app::models::{Game, GameResult, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn finish_a_game(user: &User) -> laravel::Result<()> {
    let game = create!(Game {
        room_code: "ABCD",
        mode: "CLASSIC",
        target_score: 200,
        variant_rules: json!({}),
    })
    .await?;
    create!(GameResult {
        game_id: game.id,
        user_id: user.id,
        final_score: 200,
        placement: 1,
        won: true,
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn guests_idle_for_a_month_are_pruned(app: Application) -> laravel::Result<()> {
    let idle = User::factory().guest().create().await?;
    let playing = User::factory().guest().create().await?;
    let seated = User::factory().guest().create().await?;
    let member = User::factory().create().await?;

    app.travel(31.days());
    let new = User::factory().guest().create().await?;
    finish_a_game(&playing).await?;
    rooms::open(&seated, &LobbyOptions::default(), false).await?;

    app::console::prune_guests().await?;

    app.assert_model_missing(&idle).await;
    app.assert_model_exists(&playing).await;
    app.assert_model_exists(&seated).await;
    app.assert_model_exists(&member).await;
    app.assert_model_exists(&new).await;

    Ok(())
}
