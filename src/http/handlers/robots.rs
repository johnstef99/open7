use laravel::prelude::*;

use crate::http::handlers::sitemap;

pub async fn show() -> laravel::Result<Response> {
    let sitemap = route!(sitemap::show)?;

    Ok(format!("User-agent: *\nAllow: /\n\nSitemap: {sitemap}\n")
        .with_header("content-type", "text/plain; charset=utf-8"))
}
