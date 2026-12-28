//! Port of Symfony\Component\Notifier\Bridge\PagerDuty\PagerDutyOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pager-duty-notifier PagerDutyOptions.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::{array, at, get, text};
use symfony_notifier::{Error, Result};

/// `\DateTimeInterface::RFC3339_EXTENDED`.
const RFC3339_EXTENDED: &str = "Y-m-d\\TH:i:s.vP";

/// `final class PagerDutyOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone)]
pub struct PagerDutyOptions {
    options: PhpArray,
}

impl PagerDutyOptions {
    /// `PagerDutyOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\PagerDuty\\PagerDutyOptions";

    /// `new PagerDutyOptions($routingKey, $eventAction, $severity,
    /// $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown event action or
    /// severity, a timestamp not in `RFC3339_EXTENDED` format, or no
    /// `dedup_key` for `acknowledge` and `resolve`.
    pub fn new(
        routing_key: &str,
        event_action: &str,
        severity: &str,
        options: PhpArray,
    ) -> Result<Self> {
        Self::with_clock(routing_key, event_action, severity, options, None)
    }

    /// The same with the `$clock` argument: the clock of the default
    /// timestamp, in place of the global clock.
    ///
    /// # Errors
    ///
    /// See [`Self::new()`].
    pub fn with_clock(
        routing_key: &str,
        event_action: &str,
        severity: &str,
        options: PhpArray,
        clock: Option<&SharedClock>,
    ) -> Result<Self> {
        if !["trigger", "acknowledge", "resolve"].contains(&event_action) {
            return Err(Error::invalid_argument(
                "Invalid \"event_action\" option given.",
            ));
        }

        if !["critical", "warning", "error", "info"].contains(&severity) {
            return Err(Error::invalid_argument(
                "Invalid \"severity\" option given.",
            ));
        }

        let mut this = Self { options };
        let given_timestamp = get(at(&this.options, "payload"), "timestamp");
        let timestamp = if given_timestamp.is_truthy() {
            DateTimeImmutable::create_from_format(RFC3339_EXTENDED, &text(given_timestamp), None)
                .map_err(|_| {
                    Error::invalid_argument(
                        "Timestamp date must be in \"RFC3339_EXTENDED\" format.",
                    )
                })?
        } else {
            clock.map_or_else(|| Clock::get().now(), |clock| clock.now())
        };

        this.options.insert("routing_key", Value::from(routing_key));
        this.options
            .insert("event_action", Value::from(event_action));
        let mut payload = array([
            ("severity", Value::from(severity)),
            ("timestamp", Value::from(timestamp.format(RFC3339_EXTENDED))),
        ]);
        if let Value::Array(given) = at(&this.options, "payload") {
            payload.union(given);
        }
        this.options.insert("payload", Value::Array(payload));

        let dedup_key = at(&this.options, "dedup_key").clone();
        if dedup_key.is_null() && ["acknowledge", "resolve"].contains(&event_action) {
            return Err(Error::invalid_argument(
                "Option \"dedup_key\" must be set for event actions: \"acknowledge\" & \"resolve\".",
            ));
        }

        Ok(this)
    }

    /// `attachImage($src, $href, $alt)`: an empty `href` is the `src`.
    #[must_use]
    pub fn attach_image(self, src: &str, href: &str, alt: &str) -> Self {
        let href = if href.is_empty() || href == "0" {
            src
        } else {
            href
        };
        self.append(
            "images",
            array([
                ("src", Value::from(src)),
                ("href", Value::from(href)),
                ("alt", Value::from(alt)),
            ]),
        )
    }

    /// `attachLink($href, $text)`.
    #[must_use]
    pub fn attach_link(self, href: &str, text: &str) -> Self {
        self.append(
            "links",
            array([("href", Value::from(href)), ("text", Value::from(text))]),
        )
    }

    /// `attachCustomDetails($customDetails)`: added to the details
    /// (`+`, the first value of a key stays).
    #[must_use]
    pub fn attach_custom_details(mut self, custom_details: &PhpArray) -> Self {
        let mut payload = match at(&self.options, "payload") {
            Value::Array(payload) => payload.clone(),
            _ => PhpArray::new(),
        };
        let mut details = match payload.get(&Key::from("custom_details")) {
            Some(Value::Array(details)) => details.clone(),
            _ => PhpArray::new(),
        };
        details.union(custom_details);
        payload.insert("custom_details", Value::Array(details));
        self.options.insert("payload", Value::Array(payload));
        self
    }

    /// `$this->options[$key][] = $entry`.
    fn append(mut self, key: &str, entry: PhpArray) -> Self {
        let mut list = match self.options.get(&Key::from(key)) {
            Some(Value::Array(list)) => list.clone(),
            _ => PhpArray::new(),
        };
        // A list of entries has a free next index.
        let _ = list.push(Value::Array(entry));
        self.options.insert(key, Value::Array(list));
        self
    }
}

impl MessageOptionsInterface for PagerDutyOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        match at(&self.options, "routing_key") {
            Value::Null => None,
            routing_key => Some(text(routing_key)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
