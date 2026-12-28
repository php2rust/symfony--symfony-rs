//! Port of Symfony\Bridge\Doctrine\Form\EventListener\MergeDoctrineCollectionListener.php:
//! merges changes from the request to a `Doctrine\Common\Collections\Collection`
//! instance.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/EventListener/MergeDoctrineCollectionListener.php

use php2rs_compatibility_tools::value::Value;
use php2rust_doctrine_orm::collection_object::{self as collection, CollectionRef};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_event_dispatcher::{
    Callable as DispatcherCallable, EventDispatcherInterface, EventObject, EventSubscriber,
    Subscription, Throwable, UndefinedMethod,
};
use symfony_form::exception::Error;
use symfony_form::form_event::FormEvent;
use symfony_form::form_events;

/// `MergeDoctrineCollectionListener::class`.
pub const CLASS: &str =
    "Symfony\\Bridge\\Doctrine\\Form\\EventListener\\MergeDoctrineCollectionListener";

/// `MergeDoctrineCollectionListener`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MergeDoctrineCollectionListener;

/// `\count($data)`.
fn count(data: &Value) -> Result<i64, Error> {
    match data {
        Value::Array(array) => Ok(i64::try_from(array.len()).unwrap_or(i64::MAX)),
        Value::Object(object) => match object.php_count() {
            Some(count) => count.map_err(Error::php),
            None => Err(Error::unexpected_type(data, "Countable|array")),
        },
        _ => Err(Error::unexpected_type(data, "Countable|array")),
    }
}

impl MergeDoctrineCollectionListener {
    /// `onSubmit($event)`.
    ///
    /// # Errors
    ///
    /// What the form or the collection throws.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "upstream's listener method"
    )]
    pub fn on_submit(&self, event: &mut FormEvent) -> Result<(), Error> {
        let collection = event.get_form().get_data()?;
        let data = event.get_data().clone();

        // If all items were removed, call clear which has a higher
        // performance on persistent collections
        if CollectionRef::of(&collection).is_some() && 0 == count(&data)? {
            run_now(collection::clear(&collection)).map_err(Error::php)?;
        }
        Ok(())
    }
}

impl DispatcherCallable for MergeDoctrineCollectionListener {
    fn class(&self) -> &'static str {
        CLASS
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
        match method {
            "onSubmit" => self.on_submit(event).map_err(|e| Box::new(e) as Throwable),
            _ => Err(UndefinedMethod::error(self.class(), method)),
        }
    }
}

impl EventSubscriber for MergeDoctrineCollectionListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        // Higher priority than core MergeCollectionListener so that this one
        // is called before
        vec![(
            form_events::SUBMIT,
            Subscription::Methods(vec![("onSubmit", 5)]),
        )]
    }
}
