//! Port of Symfony\Bundle\FrameworkBundle\Test\WebhookAssertionsTrait.php:
//! the assertions a `KernelTestCase` makes on the webhooks that the
//! application sent with the "webhook.transport" service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/WebhookAssertionsTrait.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::json::{
    JSON_PARTIAL_OUTPUT_ON_ERROR, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_webhook::bundle::services::traceable_transport_of;
use symfony_webhook::messenger::SendWebhookMessage;

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::{AssertionError, assert_count, empty_array, fail, not_empty_array};

/// `encodeWebhookPayload($payload)`.
fn encode_webhook_payload(payload: &PhpArray) -> String {
    encode(
        &Value::Array(payload.clone()),
        JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PARTIAL_OUTPUT_ON_ERROR,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .unwrap_or_default()
}

/// `describeWebhook($event, $payload)`.
fn describe_webhook(event: Option<&str>, payload: Option<&PhpArray>) -> String {
    let conditions: Vec<String> = event
        .map(|event| format!("event \"{event}\""))
        .into_iter()
        .chain(payload.map(|payload| format!("payload {}", encode_webhook_payload(payload))))
        .collect();
    if conditions.is_empty() {
        "webhook".to_owned()
    } else {
        format!("webhook with {}", conditions.join(" and "))
    }
}

/// Whether `filterSentWebhooks($webhooks, $event, $payload)` gives none.
fn has_no_webhook(
    webhooks: &[SendWebhookMessage],
    event: Option<&str>,
    payload: Option<&PhpArray>,
) -> bool {
    !webhooks.iter().any(|webhook| {
        event.is_none_or(|event| event == webhook.get_event().get_name())
            && payload.is_none_or(|payload| {
                loose_equals(
                    &Value::Array(payload.clone()),
                    &Value::Array(webhook.get_event().get_payload().clone()),
                )
            })
    })
}

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// `assertWebhookCount($count, $url, $message)`: the number of webhooks
    /// sent, to the given URL when there is one.
    ///
    /// # Errors
    ///
    /// The count differs, or the webhooks cannot be read.
    pub fn assert_webhook_count(
        &self,
        count: usize,
        url: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let default = format!(
            "Failed asserting that {count} webhook(s) were sent{}.",
            url.map_or_else(String::new, |url| format!(" to \"{url}\""))
        );
        assert_count(
            count,
            self.get_sent_webhooks(url)?.len(),
            if message.is_empty() {
                &default
            } else {
                message
            },
        )
    }

    /// `assertWebhookSent($url, $event, $payload, $message)`: a webhook was
    /// sent to the given URL, with the given event name and payload when
    /// there are some.
    ///
    /// # Errors
    ///
    /// No such webhook was sent, or the webhooks cannot be read.
    pub fn assert_webhook_sent(
        &self,
        url: &str,
        event: Option<&str>,
        payload: Option<&PhpArray>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let webhooks = self.get_sent_webhooks(Some(url))?;
        let sent: Vec<String> = webhooks
            .iter()
            .map(|webhook| {
                format!(
                    "\"{}\" with payload {}",
                    webhook.get_event().get_name(),
                    encode_webhook_payload(webhook.get_event().get_payload())
                )
            })
            .collect();
        let sent = if sent.is_empty() {
            "No webhook was sent to this URL".to_owned()
        } else {
            format!("Webhooks sent to this URL: {}", sent.join(", "))
        };
        let default = format!(
            "Failed asserting that a {} was sent to \"{url}\". {sent}.",
            describe_webhook(event, payload)
        );
        if has_no_webhook(&webhooks, event, payload) {
            return Err(empty_array(if message.is_empty() {
                &default
            } else {
                message
            }));
        }
        Ok(())
    }

    /// `assertWebhookNotSent($url, $event, $payload, $message)`: no webhook
    /// was sent to the given URL, with the given event name and payload when
    /// there are some.
    ///
    /// # Errors
    ///
    /// Such a webhook was sent, or the webhooks cannot be read.
    pub fn assert_webhook_not_sent(
        &self,
        url: &str,
        event: Option<&str>,
        payload: Option<&PhpArray>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let webhooks = self.get_sent_webhooks(Some(url))?;
        let default = format!(
            "Failed asserting that no {} was sent to \"{url}\".",
            describe_webhook(event, payload)
        );
        if !has_no_webhook(&webhooks, event, payload) {
            return Err(not_empty_array(if message.is_empty() {
                &default
            } else {
                message
            }));
        }
        Ok(())
    }

    /// `getSentWebhooks($url)`: the webhooks sent, to the given URL when
    /// there is one, the oldest first.
    ///
    /// # Errors
    ///
    /// The Webhook component is not enabled with an HTTP client, or a service
    /// cannot be made.
    pub fn get_sent_webhooks(
        &self,
        url: Option<&str>,
    ) -> Result<Vec<SendWebhookMessage>, AssertionError> {
        let id = "webhook.transport.traceable";
        let transports = self
            .with_test_container(|container| {
                if !container.has(id)? {
                    return Ok(None);
                }
                let mut transports = container.get_kept_state(id);
                transports.extend(container.get(id, InvalidBehavior::Exception)?);
                Ok(Some(transports))
            })
            .map_err(|error| AssertionError::Thrown(Box::new(error)))?;
        let Some(transports) = transports else {
            return fail(
                "The Webhook component must be enabled with an HTTP client to make webhook assertions. Did you forget to require symfony/webhook or symfony/http-client?",
            );
        };

        Ok(transports
            .iter()
            .filter_map(traceable_transport_of)
            .flat_map(|transport| transport.get_sent_webhooks())
            .filter(|webhook| url.is_none_or(|url| url == webhook.get_subscriber().get_url()))
            .collect())
    }
}
