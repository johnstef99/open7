use laravel::prelude::*;

use crate::http::handlers::{guest_session, how_to_play, privacy, registration, session, terms};

/// Lists the pages anyone can read. Everything else needs an account, so search engines can't see it anyway.
pub async fn show() -> laravel::Result<Response> {
    let pages = [
        route!(session::create)?,
        route!(guest_session::create)?,
        route!(registration::create)?,
        route!(how_to_play::show)?,
        route!(privacy::show)?,
        route!(terms::show)?,
    ];
    let urls: String = pages
        .iter()
        .map(|page| format!("  <url><loc>{page}</loc></url>\n"))
        .collect();

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"
    )
    .with_header("content-type", "application/xml; charset=utf-8"))
}
