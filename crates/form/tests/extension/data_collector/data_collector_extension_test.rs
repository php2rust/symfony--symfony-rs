//! Port of Symfony\Component\Form\Tests\Extension\DataCollector\DataCollectorExtensionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/DataCollector/DataCollectorExtensionTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::extension::data_collector::types::DataCollectorTypeExtension;
use php2rs_rustfony_form::extension::data_collector::{
    DataCollectorExtension, FormDataCollector, FormDataExtractor, data_collector_extension,
};
use php2rs_rustfony_form::form_extension_interface::FormExtensionInterface;

/// `setUp()`.
fn extension() -> DataCollectorExtension {
    data_collector_extension(Arc::new(Mutex::new(FormDataCollector::new(Arc::new(
        FormDataExtractor::new(),
    )))))
}

#[test]
fn testLoadTypeExtensions() -> Result<(), Error> {
    let type_extensions = extension().get_type_extensions(form_type::CLASS)?;

    assert_eq!(1, type_extensions.len());
    assert!(
        type_extensions[0]
            .as_any()
            .is::<DataCollectorTypeExtension>()
    );
    Ok(())
}
