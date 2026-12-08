use app::models::User;
use laravel::testing::prelude::*;
use laravel::url;

/// CI runs without `APP_NAME`, so titles end in whatever the app is called there.
fn titled(page: &str) -> String {
    format!("{page} · {}", laravel::config().app.name)
}

#[laravel::test]
async fn the_front_page_has_a_share_preview_and_is_indexable(app: Application) {
    app.get("/login")
        .await
        .assert_head()
        .title(&titled("Free push-your-luck card game online"))
        .meta("robots", "index, follow")
        .meta("og:title", &titled("Free push-your-luck card game online"))
        .meta("og:image", &url::to("/assets/share.jpg"))
        .meta("og:image:width", "1200")
        .meta("twitter:card", "summary_large_image")
        .link("canonical", &url::to("/login"))
        .schema("VideoGame");
}

#[laravel::test]
async fn public_pages_are_indexable(app: Application) {
    for (url, title) in [
        ("/guest", "Play as guest"),
        ("/register", "Create an account"),
        ("/how-to-play", "How to play"),
        ("/privacy", "Privacy policy"),
        ("/terms", "Terms"),
    ] {
        app.get(url)
            .await
            .assert_head()
            .title(&titled(title))
            .meta("robots", "index, follow")
            .has("description")
            .has("og:image");
    }
}

#[laravel::test]
async fn pages_behind_a_login_stay_out_of_search_results(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/forgot-password")
        .await
        .assert_head()
        .meta("robots", "noindex, follow");
    app.get("/")
        .acting_as(&user)
        .await
        .assert_head()
        .meta("robots", "noindex, follow");

    Ok(())
}

#[laravel::test]
async fn robots_txt_points_to_the_sitemap_of_public_pages(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see(&format!("Sitemap: {}", url::to("/sitemap.xml")));

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see(&format!("<loc>{}</loc>", url::to("/login")))
        .assert_see(&format!("<loc>{}</loc>", url::to("/how-to-play")))
        .assert_dont_see("/rankings");
}
