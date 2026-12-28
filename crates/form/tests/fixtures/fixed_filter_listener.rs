//! Port of Tests/Fixtures/FixedFilterListener.php.
//!
//! Upstream: symfony/form Tests/Fixtures/FixedFilterListener.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::form_event::FormEvent;
use php2rs_rustfony_form::form_events;
use symfony_event_dispatcher::{
    EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

/// `FixedFilterListener`: replaces the event data by a fixed mapping.
#[derive(Debug, Default)]
pub struct FixedFilterListener {
    pre_submit: PhpArray,
    on_submit: PhpArray,
    pre_set_data: PhpArray,
}

impl FixedFilterListener {
    /// `new FixedFilterListener(['preSubmit' => ..., 'onSubmit' => ...,
    /// 'preSetData' => ...])`.
    pub fn new(pre_submit: PhpArray, on_submit: PhpArray, pre_set_data: PhpArray) -> Self {
        Self {
            pre_submit,
            on_submit,
            pre_set_data,
        }
    }
}

/// `isset($mapping[$data])` then `$event->setData($mapping[$data])`.
fn filter(mapping: &PhpArray, event: &mut FormEvent, data: &Value) -> Result<(), Throwable> {
    if let Some(mapped) = Key::from_value(data).and_then(|key| mapping.get(&key)) {
        event
            .set_data(mapped.clone())
            .map_err(|e| Box::new(e) as Throwable)?;
    }
    Ok(())
}

impl symfony_event_dispatcher::Callable for FixedFilterListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Fixtures\\FixedFilterListener"
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let Some(event) = event.downcast_mut::<FormEvent>() else {
            return Ok(());
        };
        let data = event.get_data().clone();
        match method {
            "preSubmit" => filter(&self.pre_submit, event, &data),
            "onSubmit" => filter(&self.on_submit, event, &data),
            "preSetData" => {
                let data = if matches!(data, Value::Null) {
                    Value::from("")
                } else {
                    data
                };
                filter(&self.pre_set_data, event, &data)
            }
            _ => Err(UndefinedMethod::error(self.class(), method)),
        }
    }
}

impl EventSubscriber for FixedFilterListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            (form_events::PRE_SUBMIT, Subscription::Method("preSubmit")),
            (form_events::SUBMIT, Subscription::Method("onSubmit")),
            (
                form_events::PRE_SET_DATA,
                Subscription::Method("preSetData"),
            ),
        ]
    }
}
