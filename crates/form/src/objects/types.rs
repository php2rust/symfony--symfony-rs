//! The form types and the type extensions of an application's own classes.
//!
//! Upstream: none

use std::any::Any;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::object::resolver_value;
use symfony_type_info::class_table;

use super::{Called, call_own, intern, is_one_of};
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::{FormRef, form_object};
use crate::form_type_extension_interface::FormTypeExtensionInterface;
use crate::form_type_interface::{FORM_TYPE, FormTypeInterface, FormTypeRef};
use crate::form_view::{FormViewRef, view_object};
use crate::objects::builder::builder_value;
use crate::util::StringUtil;

/// `FormTypeInterface::class`.
pub const TYPE_INTERFACE: &str = "Symfony\\Component\\Form\\FormTypeInterface";
/// `AbstractType::class`.
const ABSTRACT_TYPE: &str = "Symfony\\Component\\Form\\AbstractType";
/// `FormTypeExtensionInterface::class`.
pub const EXTENSION_INTERFACE: &str = "Symfony\\Component\\Form\\FormTypeExtensionInterface";

/// An object and the name of its class.
#[derive(Debug)]
struct Own {
    object: Object,
    class: &'static str,
}

impl Own {
    fn new(object: Object) -> Self {
        let class = intern(object.class());
        Self { object, class }
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        call_own(
            &self.object,
            "configureOptions",
            &[resolver_value(resolver)],
        )
        .map(drop)
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let arguments = [builder_value(builder)?, options.clone().into()];
        call_own(&self.object, "buildForm", &arguments).map(drop)
    }

    /// `buildView()` or `finishView()`.
    fn view(
        &self,
        method: &str,
        (view, form): (&FormViewRef, &FormRef),
        options: &PhpArray,
    ) -> Result<(), Error> {
        let arguments = [view_object(view), form_object(form), options.clone().into()];
        call_own(&self.object, method, &arguments).map(drop)
    }
}

/// A form type of an application's own class.
#[derive(Debug)]
pub struct OwnFormType(Own);

impl OwnFormType {
    /// The type `object`, if its class implements `FormTypeInterface`.
    #[must_use]
    pub fn of(object: &Object) -> Option<Self> {
        object
            .instance_of(TYPE_INTERFACE)
            .then(|| Self(Own::new(object.clone())))
    }

    /// `new $class()`, if the class implements `FormTypeInterface`.
    ///
    /// # Errors
    ///
    /// What the constructor throws.
    pub fn create(class: &str) -> Result<Option<Self>, Error> {
        let is_declared = class_table::exists(class) || symfony_php_classes::class_exists(class);
        let is_type = [TYPE_INTERFACE, ABSTRACT_TYPE].iter().any(|parent| {
            class_table::is_a(class, parent) || symfony_php_classes::is_a(class, parent)
        });
        if is_declared && !is_type {
            return Ok(None);
        }
        let object = crate::php::new_instance(class)?;
        Ok(object.as_object().and_then(Self::of))
    }

    /// The object of the application.
    #[must_use]
    pub const fn object(&self) -> &Object {
        &self.0.object
    }

    fn implements(&self, interface: &str) -> bool {
        self.0.object.instance_of(interface)
    }
}

impl FormTypeInterface for OwnFormType {
    fn class(&self) -> &'static str {
        self.0.class
    }

    fn get_parent(&self) -> Option<String> {
        match call_own(&self.0.object, "getParent", &[]) {
            Ok(Some(parent)) if parent.is_null() => None,
            Ok(Some(parent)) => parent
                .to_php_string()
                .map(|parent| parent.to_string_lossy().into_owned()),
            _ => Some(FORM_TYPE.to_owned()),
        }
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        self.0.configure_options(resolver)
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.build_form(builder, options)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.view("buildView", (view, form), options)
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.view("finishView", (view, form), options)
    }

    fn get_block_prefix(&self) -> String {
        let own = call_own(&self.0.object, "getBlockPrefix", &[])
            .ok()
            .flatten();
        own.and_then(|prefix| prefix.to_php_string())
            .or_else(|| StringUtil::fqcn_to_block_prefix(self.0.class.as_bytes()))
            .map_or_default(|prefix| prefix.to_string_lossy().into_owned())
    }

    fn is_button_type(&self) -> bool {
        self.implements("Symfony\\Component\\Form\\ButtonTypeInterface")
    }

    fn is_submit_button_type(&self) -> bool {
        self.implements("Symfony\\Component\\Form\\SubmitButtonTypeInterface")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `$resolvedType->getInnerType()` as a PHP value: the object of an
/// application, or a type of this port.
pub(crate) fn type_value(type_: &FormTypeRef) -> Value {
    type_.as_any().downcast_ref::<OwnFormType>().map_or_else(
        || Value::new_object(PortedType(FormTypeRef::clone(type_))),
        |own| Value::Object(own.object().clone()),
    )
}

/// A form type of this port as a PHP object.
struct PortedType(FormTypeRef);

impl std::fmt::Debug for PortedType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.class())
    }
}

impl PhpObject for PortedType {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[TYPE_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["getBlockPrefix", "getParent"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Called {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getblockprefix" => self.0.get_block_prefix().into(),
            "getparent" => self.0.get_parent().map_or(Value::Null, Value::from),
            _ => return None,
        }))
    }
}

/// A form type extension of an application's own class.
#[derive(Debug)]
pub struct OwnTypeExtension(Own);

impl OwnTypeExtension {
    /// The extension `object`, if its class implements
    /// `FormTypeExtensionInterface`.
    #[must_use]
    pub fn of(object: &Object) -> Option<Self> {
        object
            .instance_of(EXTENSION_INTERFACE)
            .then(|| Self(Own::new(object.clone())))
    }
}

impl FormTypeExtensionInterface for OwnTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        let types = call_own(&self.0.object, "getExtendedTypes", &[]);
        let types = match types {
            Ok(Some(Value::Array(types))) => types.values().cloned().collect(),
            Ok(Some(Value::Object(types))) => types
                .traverse()
                .and_then(Result::ok)
                .map_or_default(|pairs| pairs.into_iter().map(|(_, value)| value).collect()),
            _ => Vec::new(),
        };
        types
            .iter()
            .filter_map(Value::to_php_string)
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        self.0.configure_options(resolver)
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.build_form(builder, options)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.view("buildView", (view, form), options)
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.0.view("finishView", (view, form), options)
    }

    fn class(&self) -> &'static str {
        self.0.class
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
