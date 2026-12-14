//! Port of Symfony\Component\Form\Extension\DataCollector\Proxy\ResolvedTypeFactoryDataCollectorProxy.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/Proxy/ResolvedTypeFactoryDataCollectorProxy.php

use std::fmt;
use std::sync::Arc;

use super::ResolvedTypeDataCollectorProxy;
use crate::exception::Error;
use crate::extension::data_collector::form_data_collector_interface::FormDataCollectorRef;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;
use crate::resolved_form_type_factory::{
    ResolvedFormTypeFactoryInterface, ResolvedFormTypeFactoryRef,
};
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// `ResolvedTypeFactoryDataCollectorProxy`: proxy that wraps resolved
/// types into [`ResolvedTypeDataCollectorProxy`] instances.
pub struct ResolvedTypeFactoryDataCollectorProxy {
    proxied_factory: ResolvedFormTypeFactoryRef,
    data_collector: FormDataCollectorRef,
}

impl fmt::Debug for ResolvedTypeFactoryDataCollectorProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedTypeFactoryDataCollectorProxy")
            .finish_non_exhaustive()
    }
}

impl ResolvedTypeFactoryDataCollectorProxy {
    /// `ResolvedTypeFactoryDataCollectorProxy::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Extension\\DataCollector\\Proxy\\ResolvedTypeFactoryDataCollectorProxy";

    /// `new ResolvedTypeFactoryDataCollectorProxy($proxiedFactory,
    /// $dataCollector)`.
    pub const fn new(
        proxied_factory: ResolvedFormTypeFactoryRef,
        data_collector: FormDataCollectorRef,
    ) -> Self {
        Self {
            proxied_factory,
            data_collector,
        }
    }
}

impl ResolvedFormTypeFactoryInterface for ResolvedTypeFactoryDataCollectorProxy {
    fn create_resolved_type(
        &self,
        type_: FormTypeRef,
        type_extensions: Vec<FormTypeExtensionRef>,
        parent: Option<ResolvedFormTypeRef>,
    ) -> Result<ResolvedFormTypeRef, Error> {
        Ok(ResolvedTypeDataCollectorProxy::new(
            self.proxied_factory
                .create_resolved_type(type_, type_extensions, parent)?,
            Arc::clone(&self.data_collector),
        ))
    }
}
