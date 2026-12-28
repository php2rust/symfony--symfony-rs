//! The services of `FrameworkBundle`'s `form_debug.php` in a booted
//! container: `data_collector.form` (a [`FormDataCollector`] the profiler
//! holds), `data_collector.form.extractor`,
//! `form.type_extension.form.data_collector` and the
//! `form.resolved_type_factory` proxy. The form services reach the
//! profiler's collector through [`ProfiledFormDataCollector`].
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::profiler::collector::{Collector, collector};
use symfony_http_kernel::profiler::services::{
    DATA_COLLECTOR_INTERFACE, collector_of, collector_value, register_collector_class,
};

use super::services::{
    ServiceObject, add, extended_types, form_type_extension_value, required,
    resolved_type_factory_of,
};
use crate::exception::Error;
use crate::extension::core::types::form_type;
use crate::extension::data_collector::form_data_collector::{self, FormDataCollector};
use crate::extension::data_collector::proxy::ResolvedTypeFactoryDataCollectorProxy;
use crate::extension::data_collector::types::DataCollectorTypeExtension;
use crate::extension::data_collector::{
    FormDataCollectorInterface, FormDataCollectorRef, FormDataExtractor, FormDataExtractorInterface,
};
use crate::form_interface::FormRef;
use crate::form_view::FormViewRef;
use crate::resolved_form_type_factory::ResolvedFormTypeFactoryRef;

/// `FormDataCollectorInterface::class`.
const FORM_DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataCollectorInterface";

/// The interfaces of the `data_collector.form` service.
const COLLECTOR_INTERFACES: &[&str] = &[
    DATA_COLLECTOR_INTERFACE,
    "Symfony\\Contracts\\Service\\ResetInterface",
    FORM_DATA_COLLECTOR_INTERFACE,
];

/// The interfaces of `data_collector.form.extractor`.
const EXTRACTOR_INTERFACES: &[&str] =
    &["Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataExtractorInterface"];

/// The interfaces of the resolved type factory proxy.
const RESOLVED_TYPE_FACTORY_INTERFACES: &[&str] =
    &["Symfony\\Component\\Form\\ResolvedFormTypeFactoryInterface"];

/// The [`FormDataCollector`] the profiler holds, as the form extension's
/// [`FormDataCollectorInterface`].
pub struct ProfiledFormDataCollector(Collector);

impl fmt::Debug for ProfiledFormDataCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ProfiledFormDataCollector").finish()
    }
}

impl ProfiledFormDataCollector {
    /// The form collector of a `data_collector.form` service value.
    pub fn of(value: &Value) -> Option<FormDataCollectorRef> {
        let collector = collector_of(value)?;
        let is_form = collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_any()
            .is::<FormDataCollector>();
        is_form.then(|| Arc::new(Self(collector)) as FormDataCollectorRef)
    }

    /// `f` on the collector; `default` when it is not a
    /// [`FormDataCollector`] (it is: [`Self::of`] checks it).
    fn with<R>(&self, default: R, f: impl FnOnce(&mut FormDataCollector) -> R) -> R {
        let mut collector = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        collector
            .as_any_mut()
            .downcast_mut::<FormDataCollector>()
            .map_or(default, f)
    }
}

impl FormDataCollectorInterface for ProfiledFormDataCollector {
    fn collect_configuration(&self, form: &FormRef) -> Result<(), Error> {
        self.with(Ok(()), |c| c.collect_configuration(form))
    }

    fn collect_default_data(&self, form: &FormRef) -> Result<(), Error> {
        self.with(Ok(()), |c| c.collect_default_data(form))
    }

    fn collect_submitted_data(&self, form: &FormRef) -> Result<(), Error> {
        self.with(Ok(()), |c| c.collect_submitted_data(form))
    }

    fn collect_view_variables(&self, view: &FormViewRef) {
        self.with((), |c| c.collect_view_variables(view));
    }

    fn associate_form_with_view(&self, form: &FormRef, view: &FormViewRef) {
        self.with((), |c| c.associate_form_with_view(form, view));
    }

    fn build_preliminary_form_tree(&self, form: &FormRef) {
        self.with((), |c| c.build_preliminary_form_tree(form));
    }

    fn build_final_form_tree(&self, form: &FormRef, view: &FormViewRef) {
        self.with((), |c| c.build_final_form_tree(form, view));
    }

    fn get_data(&self) -> Value {
        self.with(Value::Null, |c| c.get_data())
    }
}

/// Gives the registry the constructors of the `form_debug.php` services,
/// and lets profiler storages read the form collector back.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, FormDataExtractor::CLASS, |_| {
        let extractor: Arc<dyn FormDataExtractorInterface> = Arc::new(FormDataExtractor::new());
        Ok(ServiceObject::value(
            FormDataExtractor::CLASS,
            EXTRACTOR_INTERFACES,
            extractor,
        ))
    });
    add(registry, form_data_collector::CLASS, |arguments| {
        let extractor = required(
            arguments,
            (
                form_data_collector::CLASS,
                0,
                "dataExtractor",
                EXTRACTOR_INTERFACES[0],
            ),
            ServiceObject::<dyn FormDataExtractorInterface>::of,
        )?;
        Ok(collector_value(
            form_data_collector::CLASS,
            collector(Box::new(FormDataCollector::new(extractor))),
            COLLECTOR_INTERFACES,
            Vec::new(),
            None,
        ))
    });
    add(registry, DataCollectorTypeExtension::CLASS, |arguments| {
        let data_collector = required(
            arguments,
            (
                DataCollectorTypeExtension::CLASS,
                0,
                "dataCollector",
                FORM_DATA_COLLECTOR_INTERFACE,
            ),
            ProfiledFormDataCollector::of,
        )?;
        Ok(form_type_extension_value(Arc::new(
            DataCollectorTypeExtension::new(data_collector),
        )))
    });
    extended_types(
        registry,
        DataCollectorTypeExtension::CLASS,
        &[form_type::CLASS.to_owned()],
    );
    add(
        registry,
        ResolvedTypeFactoryDataCollectorProxy::CLASS,
        |arguments| {
            let factory = required(
                arguments,
                (
                    ResolvedTypeFactoryDataCollectorProxy::CLASS,
                    0,
                    "proxiedFactory",
                    RESOLVED_TYPE_FACTORY_INTERFACES[0],
                ),
                resolved_type_factory_of,
            )?;
            let data_collector = required(
                arguments,
                (
                    ResolvedTypeFactoryDataCollectorProxy::CLASS,
                    1,
                    "dataCollector",
                    FORM_DATA_COLLECTOR_INTERFACE,
                ),
                ProfiledFormDataCollector::of,
            )?;
            let proxy: ResolvedFormTypeFactoryRef = Arc::new(
                ResolvedTypeFactoryDataCollectorProxy::new(factory, data_collector),
            );
            Ok(ServiceObject::value(
                ResolvedTypeFactoryDataCollectorProxy::CLASS,
                RESOLVED_TYPE_FACTORY_INTERFACES,
                proxy,
            ))
        },
    );
    register_collector_class(
        form_data_collector::CLASS,
        Arc::new(|data| Box::new(FormDataCollector::from_serialized(data))),
    );
}
