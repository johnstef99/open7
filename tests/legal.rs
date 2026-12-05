use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_can_read_the_privacy_policy_and_terms(app: Application) {
    for (url, component) in [("/privacy", "Legal/Privacy"), ("/terms", "Legal/Terms")] {
        app.get(url)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component)
            .has("contactEmail");
    }
}
