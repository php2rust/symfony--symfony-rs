//! Port of Symfony\Component\Form\Extension\DataCollector\Type\DataCollectorTypeExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/Type/DataCollectorTypeExtension.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Error;
use crate::extension::core::types::form_type;
use crate::extension::data_collector::event_listener::DataCollectorListener;
use crate::extension::data_collector::form_data_collector_interface::FormDataCollectorRef;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `DataCollectorTypeExtension`: type extension for collecting data of a
/// form with this type.
pub struct DataCollectorTypeExtension {
    listener: Arc<DataCollectorListener>,
}

impl fmt::Debug for DataCollectorTypeExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataCollectorTypeExtension")
            .finish_non_exhaustive()
    }
}

impl DataCollectorTypeExtension {
    /// `DataCollectorTypeExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\DataCollector\\Type\\DataCollectorTypeExtension";

    /// `new DataCollectorTypeExtension($dataCollector)`.
    pub fn new(data_collector: FormDataCollectorRef) -> Self {
        Self {
            listener: Arc::new(DataCollectorListener::new(data_collector)),
        }
    }
}

impl FormTypeExtensionInterface for DataCollectorTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add_event_subscriber(Arc::clone(&self.listener) as _)
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
