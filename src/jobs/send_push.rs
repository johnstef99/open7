use laravel::config::Section;
use laravel::http::client;
use laravel::queue::{Queueable, job};
use web_push::{
    ContentEncoding, SubscriptionInfo, Urgency, VapidSignatureBuilder, WebPushMessageBuilder, request_builder,
};

use crate::actions::notifications::Notice;
use crate::config::services::WebPush;
use crate::models::PushSubscription;

/// Sends a push notification to every browser the given users subscribed.
#[derive(Queueable)]
pub struct SendPush {
    pub user_ids: Vec<u64>,
    pub notice: Notice,
}

#[job]
impl SendPush {
    async fn handle(self, config: Section<WebPush>) -> laravel::Result<()> {
        let Some(private_key) = config.private_key.as_deref() else {
            tracing::info!("push notifications are not configured");
            return Ok(());
        };

        let payload = serde_json::to_string(&self.notice)?;

        let subscriptions = PushSubscription::query()
            .filter(PushSubscription::user_id.is_in(&self.user_ids))
            .get()
            .await?;

        for subscription in subscriptions {
            if let Err(error) = send(&subscription, private_key, &config.subject, &payload).await {
                tracing::warn!(%error, "push delivery failed");
            }
        }

        Ok(())
    }
}

async fn send(subscription: &PushSubscription, private_key: &str, subject: &str, payload: &str) -> laravel::Result<()> {
    let info = SubscriptionInfo::new(&subscription.endpoint, &subscription.p256dh, &subscription.auth);

    let mut signature = VapidSignatureBuilder::from_base64(private_key, &info).map_err(push_error)?;
    signature.add_claim("sub", subject);

    let mut message = WebPushMessageBuilder::new(&info);
    message.set_payload(ContentEncoding::Aes128Gcm, payload.as_bytes());
    message.set_vapid_signature(signature.build().map_err(push_error)?);
    message.set_ttl(5 * 60);
    message.set_urgency(Urgency::High);

    let request = request_builder::build_request::<Vec<u8>>(message.build().map_err(push_error)?);
    let mut outgoing = client::post(request.uri().to_string());
    for (name, value) in request.headers() {
        if name != "content-length" && name != "content-type" {
            outgoing = outgoing.header(name.as_str(), value.to_str().unwrap_or_default());
        }
    }

    let response = outgoing.body(request.into_body(), "application/octet-stream").await?;

    // The browser unsubscribed, so the endpoint will never work again...
    if matches!(response.status().as_u16(), 404 | 410) {
        subscription.clone().delete().await?;
    }

    Ok(())
}

fn push_error(error: web_push::WebPushError) -> laravel::Error {
    laravel::Error::msg(format!("web push: {error}"))
}
