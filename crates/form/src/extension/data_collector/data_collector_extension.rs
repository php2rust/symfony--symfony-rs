//! Port of Symfony\Component\Form\Extension\DataCollector\DataCollectorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/DataCollectorExtension.php

use std::fmt;
use std::sync::Arc;

use super::form_data_collector_interface::FormDataCollectorRef;
use super::types::DataCollectorTypeExtension;
use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::form_type_extension_interface::FormTypeExtensionRef;

/// What `new DataCollectorExtension($dataCollector)` loads: the
/// [`DataCollectorTypeExtension`].
pub struct DataCollectorLoader {
    data_collector: FormDataCollectorRef,
}

impl fmt::Debug for DataCollectorLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataCollectorLoader")
            .finish_non_exhaustive()
    }
}

impl ExtensionLoader for DataCollectorLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![Arc::new(DataCollectorTypeExtension::new(Arc::clone(
            &self.data_collector,
        )))])
    }
}

/// `DataCollectorExtension`: extension for collecting data of the forms
/// on a page.
pub type DataCollectorExtension = AbstractExtension<DataCollectorLoader>;

/// `new DataCollectorExtension($dataCollector)`.
pub fn data_collector_extension(data_collector: FormDataCollectorRef) -> DataCollectorExtension {
    AbstractExtension::new(DataCollectorLoader { data_collector })
}
