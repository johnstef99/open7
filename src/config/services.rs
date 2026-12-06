use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// VAPID keys for Web Push. Without them, room announcements are disabled.
#[derive(Debug, Clone, Section)]
pub struct WebPush {
    #[env("VAPID_PUBLIC_KEY")]
    pub public_key: Option<String>,
    #[env("VAPID_PRIVATE_KEY")]
    pub private_key: Option<String>,
    #[env("VAPID_SUBJECT", default = "mailto:admin@localhost")]
    pub subject: String,
}

/// Where the `mailpit` mailer delivers development email.
#[derive(Debug, Clone, Section)]
pub struct Mailpit {
    #[env("MAILPIT_URL", default = "http://127.0.0.1:8025")]
    pub url: String,
}

/// Where browsers find each other for voice chat. Audio goes browser to browser; TURN relays it when they can't.
#[derive(Debug, Clone, Section)]
pub struct Voice {
    /// A JSON array of ICE servers, replacing the default public STUN server.
    #[env("VOICE_ICE_SERVERS")]
    pub ice_servers: Option<String>,
    /// A JSON array of TURN URLs for a coturn server set up with `use-auth-secret`.
    #[env("VOICE_TURN_URLS")]
    pub turn_urls: Option<String>,
    #[env("VOICE_TURN_SECRET")]
    pub turn_secret: Option<String>,
}
