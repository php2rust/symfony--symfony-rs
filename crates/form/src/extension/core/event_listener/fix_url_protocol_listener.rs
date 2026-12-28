//! Port of Symfony\Component\Form\Extension\Core\EventListener\FixUrlProtocolListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/FixUrlProtocolListener.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use crate::exception::Error;
use crate::form_event::FormEvent;
use crate::form_events;

/// `FixUrlProtocolListener`: adds a default protocol to a submitted URL
/// that has none.
#[derive(Debug, Clone)]
pub struct FixUrlProtocolListener {
    default_protocol: Option<String>,
}

impl Default for FixUrlProtocolListener {
    /// `new FixUrlProtocolListener()`: `http`.
    fn default() -> Self {
        Self::new(Some("http".to_owned()))
    }
}

impl FixUrlProtocolListener {
    /// `FixUrlProtocolListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Core\\EventListener\\FixUrlProtocolListener";

    /// `new FixUrlProtocolListener($defaultProtocol)`: `None` does not
    /// change the data.
    pub const fn new(default_protocol: Option<String>) -> Self {
        Self { default_protocol }
    }

    /// `onSubmit($event)`.
    ///
    /// # Errors
    ///
    /// What setting the event's data throws.
    pub fn on_submit(&self, event: &mut FormEvent) -> Result<(), Error> {
        let Some(protocol) = self.default_protocol.as_deref().filter(|p| truthy(p)) else {
            return Ok(());
        };
        let Value::String(data) = event.get_data() else {
            return Ok(());
        };
        let data = data.as_bytes().to_vec();
        if !truthy_bytes(&data) || has_protocol(&data)? {
            return Ok(());
        }
        let mut fixed = protocol.as_bytes().to_vec();
        fixed.extend_from_slice(b"://");
        fixed.extend_from_slice(&data);
        event.set_data(Value::String(fixed.into()))
    }
}

/// A string PHP treats as true.
fn truthy(string: &str) -> bool {
    truthy_bytes(string.as_bytes())
}

fn truthy_bytes(string: &[u8]) -> bool {
    !string.is_empty() && string != b"0"
}

/// `preg_match('~^(?:[/.]|[\w+.-]+://|[^:/?@#]++@)~', $data)`.
fn has_protocol(data: &[u8]) -> Result<bool, Error> {
    let error = |message: String| {
        Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "Error", message, 0,
        ))
    };
    Pcre::new(br"~^(?:[/.]|[\w+.-]+://|[^:/?@#]++@)~")
        .map_err(|e| error(e.to_string()))?
        .is_match(data)
        .map_err(|e| error(e.to_string()))
}

impl Callable for FixUrlProtocolListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "onSubmit" {
            return Err(UndefinedMethod::error(Callable::class(self), method));
        }
        match event.downcast_mut::<FormEvent>() {
            Some(event) => self.on_submit(event).map_err(|e| Box::new(e) as Throwable),
            None => Ok(()),
        }
    }
}

impl EventSubscriber for FixUrlProtocolListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(form_events::SUBMIT, Subscription::Method("onSubmit"))]
    }
}
