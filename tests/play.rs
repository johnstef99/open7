use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_can_open_offline_play(app: Application) {
    app.get("/play").await.assert_ok().assert_inertia().component("Play");
}
