use app::models::{Game, GameResult, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn finished_game(target_score: i32, results: &[(&User, i32, bool)]) -> laravel::Result<()> {
    let winner = results.iter().find(|(.., won)| *won).map(|(user, ..)| user.id);
    let game = create!(Game {
        room_code: "ABCD",
        mode: "CLASSIC",
        target_score,
        variant_rules: json!({}),
        winner_id: winner,
        ranked: results.len() >= 2,
    })
    .await?;

    for (placement, (user, final_score, won)) in results.iter().enumerate() {
        create!(GameResult {
            game_id: game.id,
            user_id: user.id,
            final_score: *final_score,
            placement: placement as i32 + 1,
            won: *won,
        })
        .await?;
    }

    Ok(())
}

#[laravel::test]
async fn rankings_show_wins_and_best_winning_margins(app: Application) -> laravel::Result<()> {
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    finished_game(200, &[(&ada, 230, true), (&bob, 150, false)]).await?;
    finished_game(200, &[(&ada, 205, true), (&bob, 190, false)]).await?;
    finished_game(100, &[(&bob, 160, true), (&ada, 90, false)]).await?;

    app.get("/rankings")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .component("Rankings")
        .equals("winners.0.name", ada.name.as_str())
        .equals("winners.0.wins", 2)
        .equals("winners.0.gamesPlayed", 3)
        .equals("highScores.0.name", bob.name.as_str())
        .equals("highScores.0.margin", 60)
        .equals("highScores.1.margin", 30);

    Ok(())
}

#[laravel::test]
async fn rankings_can_cover_just_the_last_week(app: Application) -> laravel::Result<()> {
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    finished_game(200, &[(&ada, 230, true), (&bob, 150, false)]).await?;

    app.travel(10.days());
    finished_game(200, &[(&bob, 210, true), (&ada, 150, false)]).await?;

    app.get("/rankings?period=week")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("period", "week")
        .has_count("winners", 1)
        .equals("winners.0.name", bob.name.as_str());

    app.get("/rankings")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .has_count("winners", 2);

    Ok(())
}

#[laravel::test]
async fn games_against_only_bots_are_not_ranked(app: Application) -> laravel::Result<()> {
    let ada = User::factory().create().await?;
    finished_game(50, &[(&ada, 60, true)]).await?;

    app.get("/rankings")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .has_count("winners", 0)
        .has_count("highScores", 0);

    Ok(())
}
