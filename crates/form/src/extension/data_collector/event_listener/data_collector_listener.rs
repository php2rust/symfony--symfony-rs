//! Port of Symfony\Component\Form\Extension\DataCollector\EventListener\DataCollectorListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/EventListener/DataCollectorListener.php

use std::fmt;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use crate::exception::Error;
use crate::extension::data_collector::form_data_collector_interface::FormDataCollectorRef;
use crate::form_event::FormEvent;
use crate::form_events;

/// `DataCollectorListener`: listener that invokes a data collector for the
/// `POST_SET_DATA` and `POST_SUBMIT` events.
pub struct DataCollectorListener {
    data_collector: FormDataCollectorRef,
}

impl fmt::Debug for DataCollectorListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataCollectorListener")
            .finish_non_exhaustive()
    }
}

impl DataCollectorListener {
    /// `DataCollectorListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\DataCollector\\EventListener\\DataCollectorListener";

    /// `new DataCollectorListener($dataCollector)`.
    pub const fn new(data_collector: FormDataCollectorRef) -> Self {
        Self { data_collector }
    }

    /// `postSetData($event)`: listener for the `POST_SET_DATA` event.
    ///
    /// # Errors
    ///
    /// What the data collector throws.
    pub fn post_set_data(&self, event: &FormEvent) -> Result<(), Error> {
        let form = event.get_form();
        if form.is_root() {
            // Collect basic information about each form
            self.data_collector.collect_configuration(form)?;

            // Collect the default data
            self.data_collector.collect_default_data(form)?;
        }
        Ok(())
    }

    /// `postSubmit($event)`: listener for the `POST_SUBMIT` event.
    ///
    /// # Errors
    ///
    /// What the data collector throws.
    pub fn post_submit(&self, event: &FormEvent) -> Result<(), Error> {
        let form = event.get_form();
        if form.is_root() {
            // Collect the submitted data of each form
            self.data_collector.collect_submitted_data(form)?;

            // Assemble a form tree
            // This is done again after the view is built, but we need it here as the view is not always created.
            self.data_collector.build_preliminary_form_tree(form);
        }
        Ok(())
    }
}

impl Callable for DataCollectorListener {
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
        let Some(event) = event.downcast_mut::<FormEvent>() else {
            return Ok(());
        };
        let result = match method {
            "postSetData" => self.post_set_data(event),
            "postSubmit" => self.post_submit(event),
            _ => return Err(UndefinedMethod::error(self.class(), method)),
        };
        result.map_err(|e| Box::new(e) as Throwable)
    }
}

impl EventSubscriber for DataCollectorListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            // Low priority in order to be called as late as possible
            (
                form_events::POST_SET_DATA,
                Subscription::Prioritized("postSetData", -255),
            ),
            // Low priority in order to be called as late as possible
            (
                form_events::POST_SUBMIT,
                Subscription::Prioritized("postSubmit", -255),
            ),
        ]
    }
}
