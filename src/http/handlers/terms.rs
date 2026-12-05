use laravel::inertia::{self, Page, props};

use crate::config::legal;

pub async fn show() -> Page {
    inertia::render("Legal/Terms", props! { contactEmail => legal::contact_email() })
}
