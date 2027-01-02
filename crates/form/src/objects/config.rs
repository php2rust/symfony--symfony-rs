//! The configuration of a form as a PHP object.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use super::factory::factory_value;
use super::mapper::{DATA_MAPPER, mapper_value};
use super::request_handler::request_handler_value;
use super::transformer::{INTERFACE as TRANSFORMER, transformer_value};
use super::{Arguments, Called, is_one_of};
use crate::callable::Callable;
use crate::data_transformer_interface::DataTransformerRef;
use crate::form_config_interface::{FormConfigInterface, FormConfigRef};
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// `FormConfigInterface::class`.
pub(crate) const INTERFACE: &str = "Symfony\\Component\\Form\\FormConfigInterface";
const CLASS: &str = "Symfony\\Component\\Form\\FormConfigBuilder";

/// The methods of a configuration.
pub(crate) const METHODS: [&str; 29] = [
    "getName",
    "getPropertyPath",
    "getMapped",
    "getByReference",
    "getInheritData",
    "getCompound",
    "getType",
    "getViewTransformers",
    "getModelTransformers",
    "getDataMapper",
    "getRequired",
    "getDisabled",
    "getErrorBubbling",
    "getEmptyData",
    "getAttributes",
    "hasAttribute",
    "getAttribute",
    "getData",
    "getDataClass",
    "getDataLocked",
    "getFormFactory",
    "getAction",
    "getMethod",
    "getRequestHandler",
    "getAutoInitialize",
    "getOptions",
    "hasOption",
    "getOption",
    "getIsEmptyCallback",
];

/// The configuration of a form as a PHP object.
#[derive(Clone)]
struct ConfigObject(FormConfigRef);

impl std::fmt::Debug for ConfigObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FormConfig")
            .field(&self.0.get_name())
            .finish()
    }
}

impl PhpObject for ConfigObject {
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
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        read(&*self.0, name, Arguments(arguments))
    }
}

/// `$form->getConfig()` as a PHP value.
pub fn config_value(config: &FormConfigRef) -> Value {
    Value::new_object(ConfigObject(Arc::clone(config)))
}

/// A getter of a configuration or of a builder.
pub(crate) fn read(
    config: &dyn FormConfigInterface,
    name: &str,
    arguments: Arguments<'_>,
) -> Called {
    let optional = |text: Option<String>| text.map_or(Value::Null, Value::from);
    Some(Ok(match name.to_ascii_lowercase().as_str() {
        "getname" => config.get_name().into(),
        "getpropertypath" => config
            .get_property_path()
            .map_or(Value::Null, Value::new_object),
        "getmapped" => config.get_mapped().into(),
        "getbyreference" => config.get_by_reference().into(),
        "getinheritdata" => config.get_inherit_data().into(),
        "getcompound" => config.get_compound().into(),
        "getviewtransformers" => transformers(&config.get_view_transformers()),
        "getmodeltransformers" => transformers(&config.get_model_transformers()),
        "getdatamapper" => config
            .get_data_mapper()
            .map_or(Value::Null, |mapper| mapper_value(DATA_MAPPER, &mapper)),
        "getrequired" => config.get_required().into(),
        "getdisabled" => config.get_disabled().into(),
        "geterrorbubbling" => config.get_error_bubbling().into(),
        "getemptydata" => config.get_empty_data(),
        "getattributes" => config.get_attributes().into(),
        "hasattribute" => config.has_attribute(&arguments.text(0)).into(),
        "getattribute" => config.get_attribute(&arguments.text(0), arguments.get(1)),
        "getdata" => config.get_data(),
        "getdataclass" => optional(config.get_data_class()),
        "getdatalocked" => config.get_data_locked().into(),
        "getautoinitialize" => config.get_auto_initialize().into(),
        "getoptions" => config.get_options().into(),
        "hasoption" => config.has_option(&arguments.text(0)).into(),
        "getoption" => config.get_option(&arguments.text(0), arguments.get(1)),
        name => return read_or_throw(config, name),
    }))
}

/// The getters that a button refuses.
fn read_or_throw(config: &dyn FormConfigInterface, name: &str) -> Called {
    let value = match name {
        "gettype" => config
            .get_type()
            .map(|ty| Value::new_object(TypeObject(ty))),
        "getformfactory" => config
            .get_form_factory()
            .map(|factory| factory_value(&factory)),
        "getaction" => config.get_action().map(Value::from),
        "getmethod" => config.get_method().map(Value::from),
        "getrequesthandler" => config
            .get_request_handler()
            .map(|handler| request_handler_value(&handler)),
        "getisemptycallback" => config
            .get_is_empty_callback()
            .map(|callback| callback.as_ref().map_or(Value::Null, Callable::to_value)),
        _ => return None,
    };
    Some(value.map_err(|error| error.to_thrown()))
}

fn transformers(transformers: &[DataTransformerRef]) -> Value {
    let values = transformers
        .iter()
        .map(|transformer| transformer_value(TRANSFORMER, transformer));
    PhpArray::list(values).into()
}

/// A `ResolvedFormType` as a PHP object.
#[derive(Clone)]
struct TypeObject(ResolvedFormTypeRef);

impl std::fmt::Debug for TypeObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let class = self.0.get_inner_type().class();
        f.debug_tuple("ResolvedFormType").field(&class).finish()
    }
}

impl PhpObject for TypeObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\ResolvedFormType"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            class,
            &["Symfony\\Component\\Form\\ResolvedFormTypeInterface"],
        )
    }

    fn methods(&self) -> Vec<String> {
        ["getBlockPrefix", "getParent", "getInnerType"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Called {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getblockprefix" => self.0.get_block_prefix().into(),
            "getparent" => self
                .0
                .get_parent()
                .map_or(Value::Null, |parent| Value::new_object(Self(parent))),
            "getinnertype" => super::types::type_value(&self.0.get_inner_type()),
            _ => return None,
        }))
    }
}
