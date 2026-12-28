//! Port of Symfony\Component\Form\Extension\Core\EventListener\TrimListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/TrimListener.php

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use crate::form_event::FormEvent;
use crate::form_events;
use crate::util::string_util::StringUtil;

/// `TrimListener`: trims submitted strings.
#[derive(Debug, Default, Clone, Copy)]
pub struct TrimListener;

impl TrimListener {
    /// `preSubmit($event)`.
    ///
    /// # Errors
    ///
    /// What setting the event's data throws.
    pub fn pre_submit(event: &mut FormEvent) -> Result<(), crate::exception::Error> {
        let Value::String(data) = event.get_data() else {
            return Ok(());
        };
        let trimmed = StringUtil::trim(data.as_bytes());
        event.set_data(Value::String(trimmed))
    }
}

impl Callable for TrimListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Extension\\Core\\EventListener\\TrimListener"
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "preSubmit" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        match event.downcast_mut::<FormEvent>() {
            Some(event) => Self::pre_submit(event).map_err(|e| Box::new(e) as Throwable),
            None => Ok(()),
        }
    }
}

impl EventSubscriber for TrimListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(form_events::PRE_SUBMIT, Subscription::Method("preSubmit"))]
    }
}
