//! Port of Symfony\Component\Form\Tests\Extension\DataCollector\Type\DataCollectorTypeExtensionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/DataCollector/Type/DataCollectorTypeExtensionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::data_collector::types::DataCollectorTypeExtension;
use php2rs_rustfony_form::extension::data_collector::{FormDataCollector, FormDataExtractor};
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{FormBuilder, FormFactory, FormRegistry, form_events};
use symfony_event_dispatcher::{EventDispatcher, ListenerIntrospectionInterface};

/// `setUp()`.
fn extension() -> DataCollectorTypeExtension {
    DataCollectorTypeExtension::new(Arc::new(Mutex::new(FormDataCollector::new(Arc::new(
        FormDataExtractor::new(),
    )))))
}

#[test]
fn testGetExtendedType() {
    assert_eq!(
        vec!["Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType".to_owned()],
        extension().get_extended_types()
    );
}

#[test]
fn testBuildForm() -> Result<(), Error> {
    let event_dispatcher = Arc::new(EventDispatcher::new());
    assert!(!event_dispatcher.has_listeners(Some(form_events::PRE_SET_DATA)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::POST_SET_DATA)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::PRE_SUBMIT)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::SUBMIT)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::POST_SUBMIT)));

    let builder = FormBuilder::new(
        None,
        None,
        Arc::clone(&event_dispatcher) as _,
        FormFactory::new(Arc::new(FormRegistry::new(
            Vec::new(),
            Arc::new(ResolvedFormTypeFactory),
        ))),
        PhpArray::new(),
    )?;
    extension().build_form(&*builder, &PhpArray::new())?;

    assert!(!event_dispatcher.has_listeners(Some(form_events::PRE_SET_DATA)));
    assert!(event_dispatcher.has_listeners(Some(form_events::POST_SET_DATA)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::PRE_SUBMIT)));
    assert!(!event_dispatcher.has_listeners(Some(form_events::SUBMIT)));
    assert!(event_dispatcher.has_listeners(Some(form_events::POST_SUBMIT)));
    Ok(())
}
