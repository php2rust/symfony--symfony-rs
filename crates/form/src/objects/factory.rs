//! The form factory as a PHP object.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use super::builder::builder_value;
use super::{Arguments, Called, is_one_of};
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderRef;
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::form_object;
use crate::form_type_interface::FORM_TYPE;

/// `FormFactory::class`.
const CLASS: &str = "Symfony\\Component\\Form\\FormFactory";
/// `FormFactoryInterface::class`.
const INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// A form factory as a PHP object.
#[derive(Clone)]
pub struct FactoryObject(FormFactoryRef);

impl std::fmt::Debug for FactoryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFactory").finish_non_exhaustive()
    }
}

/// `factory` as a PHP value.
pub fn factory_value(factory: &FormFactoryRef) -> Value {
    Value::new_object(FactoryObject(Arc::clone(factory)))
}

/// The factory that a PHP value holds ([`factory_value`]).
pub fn factory_of(value: &Value) -> Option<FormFactoryRef> {
    let object = value.as_object()?.downcast_ref::<FactoryObject>()?;
    Some(Arc::clone(&object.0))
}

impl FactoryObject {
    /// The builder of `create*($type, $data, $options)`, whose arguments
    /// begin at `from`.
    fn builder(
        &self,
        name: Option<&str>,
        arguments: Arguments<'_>,
        from: usize,
    ) -> Result<FormBuilderRef, Error> {
        let type_ = arguments
            .optional_text(from)
            .unwrap_or_else(|| FORM_TYPE.to_owned());
        let data = arguments.get(from + 1);
        let options = arguments.array(from + 2);
        match name {
            Some(name) => self.0.create_named_builder(name, &type_, data, options),
            None => self.0.create_builder(&type_, data, options),
        }
    }
}

impl PhpObject for FactoryObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        [
            "create",
            "createNamed",
            "createForProperty",
            "createBuilder",
            "createNamedBuilder",
            "createBuilderForProperty",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        let arguments = Arguments(arguments);
        let (is_form, builder) = match name.to_ascii_lowercase().as_str() {
            "create" => (true, self.builder(None, arguments, 0)),
            "createbuilder" => (false, self.builder(None, arguments, 0)),
            "createnamed" => (true, self.builder(Some(&arguments.text(0)), arguments, 1)),
            "createnamedbuilder" => (false, self.builder(Some(&arguments.text(0)), arguments, 1)),
            method @ ("createforproperty" | "createbuilderforproperty") => {
                let builder = self.0.create_builder_for_property(
                    &arguments.text(0),
                    &arguments.text(1),
                    arguments.get(2),
                    arguments.array(3),
                );
                (method == "createforproperty", builder)
            }
            _ => return None,
        };
        let value = builder.and_then(|builder| {
            if is_form {
                builder.get_form().map(|form| form_object(&form))
            } else {
                builder_value(&*builder)
            }
        });
        Some(value.map_err(|error| error.to_thrown()))
    }
}
