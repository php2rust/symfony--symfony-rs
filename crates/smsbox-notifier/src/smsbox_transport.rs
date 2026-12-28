//! Port of Symfony\Component\Notifier\Bridge\Smsbox\SmsboxTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier SmsboxTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::SmsboxOptions;
use crate::enums::{Mode, Strategy};

const HOST: &str = "api.smsbox.pro";

/// `final class SmsboxTransport extends AbstractTransport`.
pub struct SmsboxTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    mode: Mode,
    strategy: Strategy,
    sender: Option<String>,
}

impl std::fmt::Debug for SmsboxTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsboxTransport")
            .field("mode", &self.mode)
            .field("strategy", &self.strategy)
            .field("sender", &self.sender)
            .finish_non_exhaustive()
    }
}

/// A compiled pattern, or the `LogicException` of a bad one (a bug).
fn pcre(pattern: &str) -> Result<Pcre> {
    Pcre::new(pattern.as_bytes()).map_err(|e| Error::logic(e.to_string()))
}

/// `[$options[$first], $options[$second]] = $options[$from];
/// unset($options[$from]);`.
fn split_pair(options: &mut PhpArray, from: &str, first: &str, second: &str) {
    if options.get(&from.into()).is_none_or(Value::is_null) {
        return;
    }
    let pair = options.get(&from.into()).cloned().unwrap_or_default();
    let item = |index: i64| match &pair {
        Value::Array(pair) => pair.get(&Key::Int(index)).cloned().unwrap_or_default(),
        _ => Value::Null,
    };
    options.insert(first, item(0));
    options.insert(second, item(1));
    options.remove(&from.into());
}

impl SmsboxTransport {
    /// `SmsboxTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxTransport";

    /// `new SmsboxTransport($apiKey, $mode, $strategy, $sender, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        mode: Mode,
        strategy: Strategy,
        sender: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            mode,
            strategy,
            sender: sender.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let mut dsn = format!(
            "smsbox://{}?mode={}&strategy={}",
            self.get_endpoint(),
            self.mode.value(),
            self.strategy.value()
        );

        if Mode::Expert == self.mode {
            dsn.push_str("&sender=");
            dsn.push_str(self.sender.as_deref().unwrap_or_default());
        }

        dsn
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, SmsboxOptions>(message)
    }

    /// The `variable` option: the values joined into `dest`.
    fn add_variables(options: &mut PhpArray, variable: &Value) -> Result<()> {
        let msg = text(at(options, "msg"));
        let numbers = pcre("%([0-9]+)%")?
            .captures_all(msg.as_bytes())
            .unwrap_or_default();
        let occurrence_val_msg_max = numbers
            .iter()
            .filter_map(|groups| groups.first().copied().flatten())
            .filter_map(|(start, end)| msg.get(start..end)?.parse::<i64>().ok())
            .max()
            .ok_or_else(|| {
                Error::from_throwable(Box::new(php2rs_compatibility_tools::value::Thrown::new(
                    "ValueError",
                    "max(): Argument #1 ($value) must contain at least one element",
                    0,
                )))
            })?;
        let variables: Vec<String> = match variable {
            Value::Array(variables) => variables.values().map(text).collect(),
            other => vec![text(other)],
        };

        if usize::try_from(occurrence_val_msg_max).ok() != Some(variables.len()) {
            return Err(Error::invalid_argument(format!(
                "You must have the same amount of index in your array as you have variable. Expected {occurrence_val_msg_max} variable, got {}.",
                variables.len()
            )));
        }

        let variable_str = variables
            .iter()
            .map(|value| value.replace(',', "%d44%").replace(';', "%d59%"))
            .collect::<Vec<_>>()
            .join(";");
        let dest = format!("{};{variable_str}", text(at(options, "dest")));
        options.insert("dest", Value::from(dest.as_str()));
        options.insert("personnalise", Value::Int(1));
        options.remove(&"variable".into());
        Ok(())
    }

    /// The message reference of the reply (`OK <reference>`).
    fn reference(response: &symfony_http_client::Response) -> Result<String> {
        let status_code = status_code(response, "Could not reach the remote Smsbox server.")?;

        if 200 != status_code {
            let error = to_array(response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\" ({}).",
                    text(at(&error, "description")),
                    text(at(&error, "code"))
                ),
                response,
            ));
        }

        let body = content(response)?;
        let not_ok = || {
            Error::http_transport(
                format!("Unable to send the SMS: \"{body}\" (400)."),
                response,
            )
        };
        if !preg_match("/^OK .*/", &body)? {
            return Err(not_ok());
        }

        let reference = pcre("/^OK (\\d+)/")?
            .captures_from(body.as_bytes(), 0)
            .unwrap_or(None)
            .and_then(|groups| groups.get(1).copied().flatten())
            .and_then(|(start, end)| body.get(start..end).map(str::to_owned));
        let Some(reference) = reference else {
            return Err(not_ok());
        };

        Ok(reference)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let phone_cleaned = String::from_utf8_lossy(
            &pcre("/[^0-9+]+/")?
                .replace(sms.get_phone().as_bytes(), b"")
                .unwrap_or_default(),
        )
        .into_owned();
        if !preg_match("/^(\\+|)[0-9]{7,14}$/", &phone_cleaned)? {
            return Err(Error::invalid_argument("Invalid phone number."));
        }

        let given = message.options();
        let mut options = given
            .as_ref()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let date_time = given.as_ref().and_then(|options| {
            (&**options as &dyn Any)
                .downcast_ref::<SmsboxOptions>()
                .and_then(|options| options.get_date_time().cloned())
        });
        options.insert("dest", Value::from(phone_cleaned.as_str()));
        options.insert("msg", Value::from(sms.subject()));
        options.insert("id", Value::Int(1));
        options.insert("usage", Value::from("symfony"));
        if at(&options, "mode").is_null() {
            options.insert("mode", Value::from(self.mode.value()));
        }
        if at(&options, "strategy").is_null() {
            options.insert("strategy", Value::Int(self.strategy.value()));
        }

        // Upstream compares `Mode::Expert === $options['mode']`, an enum
        // with a string: never true, so `origine` is never set.
        options.remove(&"sender".into());

        split_pair(&mut options, "daysMinMax", "day_min", "day_max");
        split_pair(&mut options, "hoursMinMax", "hour_min", "hour_max");

        if let Some(date_time) = date_time {
            options.insert("date", Value::from(date_time.format("d/m/Y").as_str()));
            options.insert("heure", Value::from(date_time.format("H:i").as_str()));
        }

        let variable = at(&options, "variable").clone();
        if !variable.is_null() {
            Self::add_variables(&mut options, &variable)?;
        }

        let endpoint = format!(
            "{}://{}/1.1/api.php",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        (
                            "Content-Type",
                            Value::from("application/x-www-form-urlencoded"),
                        ),
                        (
                            "Authorization",
                            Value::from(format!("App {}", self.api_key).as_str()),
                        ),
                    ])),
                ),
                ("body", Value::Array(options)),
            ]),
        )?;

        let reference = Self::reference(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&reference);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsboxTransport);
