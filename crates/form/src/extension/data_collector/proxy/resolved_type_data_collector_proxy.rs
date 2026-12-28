//! Port of Symfony\Component\Form\Extension\DataCollector\Proxy\ResolvedTypeDataCollectorProxy.php.
//!
//! `setType($this)` needs the proxy as a shared type: it keeps a weak
//! reference to itself.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/Proxy/ResolvedTypeDataCollectorProxy.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::extension::data_collector::form_data_collector_interface::FormDataCollectorRef;
use crate::form_builder_interface::{FormBuilderInterface, FormBuilderRef};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::FormRef;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;
use crate::form_view::FormViewRef;
use crate::resolved_form_type_interface::{ResolvedFormTypeInterface, ResolvedFormTypeRef};

/// `ResolvedTypeDataCollectorProxy`: proxy that invokes a data collector
/// when creating a form and its view.
pub struct ResolvedTypeDataCollectorProxy {
    proxied_type: ResolvedFormTypeRef,
    data_collector: FormDataCollectorRef,
    this: Weak<Self>,
}

impl fmt::Debug for ResolvedTypeDataCollectorProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedTypeDataCollectorProxy")
            .field("proxied_type", &self.proxied_type.get_block_prefix())
            .finish_non_exhaustive()
    }
}

impl ResolvedTypeDataCollectorProxy {
    /// `ResolvedTypeDataCollectorProxy::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\DataCollector\\Proxy\\ResolvedTypeDataCollectorProxy";

    /// `new ResolvedTypeDataCollectorProxy($proxiedType, $dataCollector)`.
    pub fn new(
        proxied_type: ResolvedFormTypeRef,
        data_collector: FormDataCollectorRef,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            proxied_type,
            data_collector,
            this: this.clone(),
        })
    }
}

impl ResolvedFormTypeInterface for ResolvedTypeDataCollectorProxy {
    fn get_block_prefix(&self) -> String {
        self.proxied_type.get_block_prefix()
    }

    fn get_parent(&self) -> Option<ResolvedFormTypeRef> {
        self.proxied_type.get_parent()
    }

    fn get_inner_type(&self) -> FormTypeRef {
        self.proxied_type.get_inner_type()
    }

    fn get_type_extensions(&self) -> Vec<FormTypeExtensionRef> {
        self.proxied_type.get_type_extensions()
    }

    fn create_builder(
        &self,
        factory: &FormFactoryRef,
        name: &str,
        options: &PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let builder = self.proxied_type.create_builder(factory, name, options)?;

        builder.set_attribute(
            "data_collector/passed_options",
            Value::Array(options.clone()),
        )?;
        if let Some(this) = self.this.upgrade() {
            builder.set_type(this)?;
        }

        Ok(builder)
    }

    fn create_view(
        &self,
        form: &FormRef,
        parent: Option<&FormViewRef>,
    ) -> Result<FormViewRef, Error> {
        self.proxied_type.create_view(form, parent)
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.proxied_type.build_form(builder, options)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.proxied_type.build_view(view, form, options)
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.proxied_type.finish_view(view, form, options)?;

        // Remember which view belongs to which form instance, so that we can
        // get the collected data for a view when its form instance is not
        // available (e.g. CSRF token)
        self.data_collector.associate_form_with_view(form, view);

        // Since the CSRF token is only present in the FormView tree, we also
        // need to check the FormView tree instead of calling isRoot() on the
        // FormInterface tree
        if view.parent().is_none() {
            self.data_collector.collect_view_variables(view);

            // Re-assemble data, in case FormView instances were added, for
            // which no FormInterface instances were present (e.g. CSRF token).
            // Since finishView() is called after finishing the views of all
            // children, we can safely assume that information has been
            // collected about the complete form tree.
            self.data_collector.build_final_form_tree(form, view);
        }
        Ok(())
    }

    fn get_options_resolver(&self) -> Result<OptionsResolver, Error> {
        self.proxied_type.get_options_resolver()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
