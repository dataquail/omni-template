//! The Cloudflare bindings, each behind a port the shared crates already declare. workers-rs marks
//! its JS handles `Send` where it can (`Env`, `Queue`); for the rest (`Message`, JS futures) its
//! safe `SendWrapper` / `SendFuture` do it, so no `unsafe` is written here.

use async_trait::async_trait;
use cqrs::Envelope;
use platform_infra::events::{DomainEventQueue, QueueMessage, send_in_batches};
use platform_infra::runtime::{EmailBinding, EmailBindingMessage, EmailBindingRefused};
use worker::email::{EmailAddress, SendEmail, SendEmailBuilder};
use worker::send::{SendFuture, SendWrapper};
use worker::{Message, MessageExt, Queue, QueueRetryOptionsBuilder};

pub struct CloudflareDomainEventQueue {
    queue: Queue,
}

impl CloudflareDomainEventQueue {
    pub fn new(queue: Queue) -> Self {
        Self { queue }
    }
}

#[async_trait]
impl DomainEventQueue for CloudflareDomainEventQueue {
    async fn send(&self, envelopes: &[Envelope]) -> Vec<Envelope> {
        let queue = &self.queue;
        send_in_batches(envelopes, |batch| {
            SendFuture::new(async move { queue.send_batch(batch).await })
        })
        .await
    }
}

/// The Worker's `send_email` binding (Cloudflare Email Service), handed the structured message
/// the TS server hands it.
pub struct CloudflareEmailBinding {
    binding: SendEmail,
}

impl CloudflareEmailBinding {
    pub fn new(binding: SendEmail) -> Self {
        Self { binding }
    }
}

#[async_trait]
impl EmailBinding for CloudflareEmailBinding {
    async fn send(&self, message: EmailBindingMessage) -> Result<(), EmailBindingRefused> {
        let binding = &self.binding;
        SendFuture::new(async move {
            let from = EmailAddress::new(&message.from_name, &message.from_email);
            let builder = SendEmailBuilder::new_with_email_address_and_str(
                &from,
                &message.to,
                &message.subject,
            );
            builder.set_text(&message.text);
            builder.set_html(&message.html);
            binding
                .send_with_builder(&builder)
                .await
                .map(|_| ())
                .map_err(|error| EmailBindingRefused(format!("{error:?}")))
        })
        .await
    }
}

/// A queue message as the shared consumer reads it.
pub struct WorkerMessage {
    id: String,
    body: serde_json::Value,
    attempts: u32,
    message: SendWrapper<Message<serde_json::Value>>,
}

impl WorkerMessage {
    pub fn new(message: Message<serde_json::Value>) -> Self {
        Self {
            id: message.id(),
            body: message.body().clone(),
            attempts: message.attempts(),
            message: SendWrapper::new(message),
        }
    }
}

impl QueueMessage for WorkerMessage {
    fn id(&self) -> &str {
        &self.id
    }

    fn body(&self) -> &serde_json::Value {
        &self.body
    }

    fn attempts(&self) -> u32 {
        self.attempts
    }

    fn ack(&self) {
        self.message.ack();
    }

    fn retry(&self, delay_seconds: u64) {
        let delay = u32::try_from(delay_seconds).unwrap_or(u32::MAX);
        self.message.retry_with_options(
            &QueueRetryOptionsBuilder::new()
                .with_delay_seconds(delay)
                .build(),
        );
    }
}
