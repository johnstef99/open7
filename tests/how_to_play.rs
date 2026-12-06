use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_can_read_how_to_play(app: Application) {
    app.get("/how-to-play")
        .await
        .assert_ok()
        .assert_inertia()
        .component("HowToPlay");
}
