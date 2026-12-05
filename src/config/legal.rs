use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Legal {
    /// Where players write about their data or the terms. Empty falls back to the address mail is sent from.
    #[env("CONTACT_EMAIL", default = "")]
    pub contact_email: String,
}

/// The address the privacy policy and terms tell players to write to.
pub fn contact_email() -> String {
    let config = laravel::config();
    let contact = &config.section::<Legal>().contact_email;

    if contact.is_empty() {
        config.mail.from.email().to_string()
    } else {
        contact.clone()
    }
}
