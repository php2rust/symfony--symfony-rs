//! Port of Symfony\Bridge\Doctrine\Tests\Form\EventListener\MergeDoctrineCollectionListenerTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/EventListener/MergeDoctrineCollectionListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::event_listener::MergeDoctrineCollectionListener;
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{ContractsEventDispatcherInterface as _, EventDispatcher};
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_config_interface::FormConfigBuilderInterface;
use symfony_form::form_event::{FormEvent, Kind};
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::{FormBuilder, form_events};

struct Case {
    collection: Value,
    dispatcher: Arc<EventDispatcher>,
}

#[fixture]
fn case() -> Case {
    Case {
        collection: ArrayCollectionObject::value(php_array!["test"]),
        dispatcher: Arc::new(EventDispatcher::new()),
    }
}

impl Case {
    /// `getForm()`.
    fn submit(&self, submitted_data: PhpArray) {
        let builder = FormBuilder::new(
            Some("name"),
            None,
            Arc::clone(&self.dispatcher) as _,
            FormFactoryBuilder::new(false).get_form_factory(),
            PhpArray::new(),
        )
        .unwrap();
        builder.set_data(self.collection.clone()).unwrap();
        builder
            .add_event_subscriber(Arc::new(MergeDoctrineCollectionListener))
            .unwrap();
        let form = builder.get_form().unwrap();
        let mut event = FormEvent::new(Kind::Form, form, Value::from(submitted_data));
        self.dispatcher
            .dispatch(&mut event, Some(form_events::SUBMIT))
            .unwrap();
    }

    fn elements(&self) -> PhpArray {
        ArrayCollectionObject::from_value(&self.collection)
            .unwrap()
            .lock()
            .to_array()
    }
}

#[rstest]
fn testOnSubmitDoNothing(case: Case) {
    case.submit(php_array!["test"]);
    let elements = case.elements();
    assert!(elements.values().any(|v| v.identical(&Value::from("test"))));
    assert_eq!(1, elements.len());
}

#[rstest]
fn testOnSubmitNullClearCollection(case: Case) {
    case.submit(PhpArray::new());
    assert!(case.elements().is_empty());
}
