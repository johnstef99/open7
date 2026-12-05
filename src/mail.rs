use laravel::http::client;
use laravel::mail::{Address, Email, SentMessage, Transport};
use serde::Deserialize;
use serde_json::{Value, json};

/// Delivers email to a local Mailpit inbox through its HTTP API, so development email can be read in a browser.
pub struct MailpitTransport {
    pub url: String,
}

#[derive(Deserialize)]
struct Accepted {
    #[serde(rename = "ID")]
    id: String,
}

impl Transport for MailpitTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let accepted: Accepted = client::post(format!("{}/api/v1/send", self.url.trim_end_matches('/')))
            .json(json!({
                "From": contact(email.from()),
                "To": email.to().iter().map(contact).collect::<Vec<_>>(),
                "Cc": email.cc().iter().map(contact).collect::<Vec<_>>(),
                "Bcc": email.bcc().iter().map(Address::email).collect::<Vec<_>>(),
                "ReplyTo": email.reply_to().iter().map(contact).collect::<Vec<_>>(),
                "Subject": email.subject(),
                "HTML": email.html().unwrap_or_default(),
                "Text": email.text().unwrap_or_default(),
            }))
            .ensure_successful()
            .await?
            .json()?;

        Ok(SentMessage::new(accepted.id))
    }
}

fn contact(address: &Address) -> Value {
    json!({ "Email": address.email(), "Name": address.name().unwrap_or_default() })
}
