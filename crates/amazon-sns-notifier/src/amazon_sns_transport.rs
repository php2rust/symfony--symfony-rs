//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\AmazonSnsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sns-notifier AmazonSnsTransport.php

use std::any::Any;
use std::sync::Arc;

use async_aws_core::configuration::Configuration;
use async_aws_core::exception::{Error as AwsError, Result as AwsResult};
use async_aws_sns::SnsClient;
use async_aws_sns::input::PublishInput;
use async_aws_sns::result::PublishResponse;
use async_aws_sns::value_object::MessageAttributeValue;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, SentMessage, SharedMessage, SmsMessage,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient};
use symfony_notifier::{Error, Result};

use crate::AmazonSnsOptions;

/// `AbstractTransport::HOST`: the default host of `getEndpoint()`.
const HOST: &str = "localhost";

/// The methods of async-aws's `SnsClient` that the transport calls
/// (upstream's tests mock them on `SnsClient`).
pub trait SnsApi: Any + Send + Sync {
    /// `publish($input)`: the input is the PHP array of `PublishInput`'s
    /// fields.
    ///
    /// # Errors
    ///
    /// What `SnsClient::publish()` throws.
    fn publish(&self, input: &PhpArray) -> AwsResult<PublishResponse>;

    /// `getConfiguration()`.
    fn get_configuration(&self) -> &Configuration;
}

impl SnsApi for SnsClient {
    fn publish(&self, input: &PhpArray) -> AwsResult<PublishResponse> {
        Self::publish(self, &publish_input(input))
    }

    fn get_configuration(&self) -> &Configuration {
        Self::get_configuration(self)
    }
}

/// `new PublishInput($input)`: the keys it knows, as strings.
fn publish_input(input: &PhpArray) -> PublishInput {
    let string = |key: &str| input.get(&Key::from(key)).and_then(text);
    PublishInput {
        region: string("@region"),
        topic_arn: string("TopicArn"),
        target_arn: string("TargetArn"),
        phone_number: string("PhoneNumber"),
        message: string("Message"),
        subject: string("Subject"),
        message_structure: string("MessageStructure"),
        message_attributes: match input.get(&Key::from("MessageAttributes")) {
            Some(Value::Array(attributes)) => Some(
                attributes
                    .iter()
                    .map(|(name, value)| {
                        let field = |key: &str| match value {
                            Value::Array(value) => value.get(&Key::from(key)).and_then(text),
                            _ => None,
                        };
                        (
                            String::from_utf8_lossy(&name.bytes()).into_owned(),
                            MessageAttributeValue {
                                data_type: field("DataType").unwrap_or_default(),
                                string_value: field("StringValue"),
                                binary_value: field("BinaryValue").map(String::into_bytes),
                            },
                        )
                    })
                    .collect(),
            ),
            _ => None,
        },
        message_deduplication_id: string("MessageDeduplicationId"),
        message_group_id: string("MessageGroupId"),
    }
}

/// A PHP value as a string, `None` for `null`.
fn text(value: &Value) -> Option<String> {
    if value.is_null() {
        return None;
    }
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// `final class AmazonSnsTransport extends AbstractTransport`.
pub struct AmazonSnsTransport {
    base: AbstractTransport,
    sns_client: Arc<dyn SnsApi>,
    client: Option<SharedHttpClient>,
}

impl std::fmt::Debug for AmazonSnsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AmazonSnsTransport")
            .field("endpoint", &self.get_endpoint())
            .finish_non_exhaustive()
    }
}

impl AmazonSnsTransport {
    /// `AmazonSnsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\AmazonSns\\AmazonSnsTransport";

    /// `new AmazonSnsTransport($snsClient, $client, $dispatcher)`.
    #[must_use]
    pub fn new(
        sns_client: Arc<dyn SnsApi>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            base: AbstractTransport::new(dispatcher),
            sns_client,
            client,
        }
    }

    /// `$this->snsClient`.
    #[must_use]
    pub const fn sns_client(&self) -> &Arc<dyn SnsApi> {
        &self.sns_client
    }

    /// The `$client` of `AbstractTransport`.
    #[must_use]
    pub const fn client(&self) -> Option<&SharedHttpClient> {
        self.client.as_ref()
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let configuration = self.sns_client.get_configuration();
        format!(
            "sns://{}?region={}",
            self.get_endpoint(),
            configuration.value("region").unwrap_or_default()
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
            || (message.downcast_ref::<ChatMessage>().is_some()
                && message
                    .options()
                    .is_some_and(|options| (&*options as &dyn Any).is::<AmazonSnsOptions>()))
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if !Self::supports_message(&**message) {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                &format!("\"{}\" or \"{}\"", SmsMessage::CLASS, ChatMessage::CLASS),
                message.class(),
            ));
        }

        let sms = message.downcast_ref::<SmsMessage>();
        if let Some(sms) = sms
            && !sms.get_from().is_empty()
        {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport does not support \"from\" in \"{}\".",
                Self::CLASS,
                SmsMessage::CLASS
            )));
        }

        let mut options = match message.options() {
            Some(options) if sms.is_none() => options.to_array(),
            _ => PhpArray::new(),
        };
        options.insert("Message", Value::from(message.subject()));

        if let Some(sms) = sms {
            options.insert("PhoneNumber", Value::from(sms.get_phone()));
        } else {
            options.insert(
                "TopicArn",
                message.recipient_id().map_or(Value::Null, Value::from),
            );
        }

        let response = self
            .sns_client
            .publish(&options)
            .map_err(|e| unable_to_send(e, None))?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        match response.get_message_id() {
            Ok(message_id) => sent_message.set_message_id(&message_id.unwrap_or_default()),
            Err(e) => return Err(unable_to_send(e, Some(&response))),
        }

        Ok(sent_message)
    }
}

/// `new TransportException('Unable to send the message.', $info['response']
/// ?? null, $info['status'] ?? 0, $exception)`.
fn unable_to_send(exception: AwsError, response: Option<&PublishResponse>) -> Error {
    const MESSAGE: &str = "Unable to send the message.";
    let info = response.and_then(|response| response.base().info().ok());
    let error = match &info {
        Some(info) => Error::http_transport(MESSAGE, &info.response).with_code(info.status),
        None => Error::transport(MESSAGE, ""),
    };
    error.with_previous(Arc::new(exception))
}

symfony_notifier::abstract_transport!(AmazonSnsTransport);
