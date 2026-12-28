//! Port of Symfony\Component\Mailer\Bridge\Azure\Tests\Webhook\AzureMalformedPayloadRequestParserTest.php.
//!
//! Upstream: symfony/azure-mailer Tests/Webhook/AzureMalformedPayloadRequestParserTest.php

use php2rs_rustfony_azure_mailer::remote_event::AzurePayloadConverter;
use php2rs_rustfony_azure_mailer::webhook::AzureRequestParser;
use rstest::rstest;
use symfony_webhook::ExceptionClass;
use symfony_webhook::client::RequestParserInterface as _;

use super::{rejection, request};

const SECRET: &str = "the-webhook-secret";

/// `getPayloads()`.
#[rstest]
#[case::not_a_list(
    r#"{"eventType": "Microsoft.Communication.EmailDeliveryReportReceived"}"#,
    "Payload is malformed."
)]
#[case::no_event_type(r#"[{"data": {"messageId": "id"}}]"#, "Payload is malformed.")]
#[case::no_message_id(
    r#"[{"eventType": "Microsoft.Communication.EmailDeliveryReportReceived", "data": {}}]"#,
    "Payload is malformed."
)]
#[case::unknown_event_type(
    r#"[{"eventType": "Microsoft.Communication.Unknown", "data": {"messageId": "id"}}]"#,
    "Unsupported event type \"Microsoft.Communication.Unknown\"."
)]
#[case::unknown_delivery_status(
    r#"[{"eventType": "Microsoft.Communication.EmailDeliveryReportReceived", "data": {"messageId": "id", "status": "Teleported", "recipient": "a@b.com", "deliveryAttemptTimeStamp": "2026-03-18T00:22:20.285574+00:00"}}]"#,
    "Unsupported delivery status \"Teleported\"."
)]
#[case::non_string_recipient(
    r#"[{"eventType": "Microsoft.Communication.EmailDeliveryReportReceived", "data": {"messageId": "id", "status": "Delivered", "recipient": ["a@b.com"], "deliveryAttemptTimeStamp": "2026-03-18T00:22:20.285574+00:00"}}]"#,
    "Payload is missing one of the \"status\", \"recipient\" or \"deliveryAttemptTimeStamp\" keys, or holds a non-string value for one of them."
)]
#[case::subscription_validation(
    r#"[{"eventType": "Microsoft.EventGrid.SubscriptionValidationEvent", "data": {"validationCode": "code"}}]"#,
    "Event Grid subscription validation is not supported, use the manual validation flow to register the endpoint."
)]
fn testParse(#[case] payload: &str, #[case] message: &str) {
    let mut request = request(&format!("/?secret={SECRET}"), payload).expect("a request");

    let error = AzureRequestParser::new(AzurePayloadConverter)
        .parse(&mut request, SECRET)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (Some(ExceptionClass::RejectWebhook), message.to_owned()),
        rejection(&error)
    );
}
