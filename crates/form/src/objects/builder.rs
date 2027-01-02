//! A form builder as a PHP object: what `buildForm()` of an application's
//! own type gets, and what the factory gives.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_property_access::PropertyPath;

use super::factory::factory_of;
use super::mapper::{INTERFACE as MAPPER, mapper_of};
use super::request_handler::{INTERFACE as HANDLER, request_handler_of};
use super::transformer::{INTERFACE as TRANSFORMER, transformer_of};
use super::{Arguments, Called, config, event, is_one_of, type_error};
use crate::callable::Callable;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::Error;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface, FormBuilderRef};
use crate::form_interface::form_object;

/// `FormBuilder::class`.
const CLASS: &str = "Symfony\\Component\\Form\\FormBuilder";
/// `FormConfigBuilder::class`, which checks the arguments.
const CONFIG_BUILDER: &str = "Symfony\\Component\\Form\\FormConfigBuilder";
/// `FormBuilderInterface::class`.
const INTERFACE: &str = "Symfony\\Component\\Form\\FormBuilderInterface";

/// The methods of the builder that are not getters of the configuration.
const METHODS: [&str; 37] = [
    "add",
    "create",
    "get",
    "remove",
    "has",
    "all",
    "count",
    "getForm",
    "getFormConfig",
    "addEventListener",
    "addEventSubscriber",
    "addViewTransformer",
    "resetViewTransformers",
    "addModelTransformer",
    "resetModelTransformers",
    "setAttribute",
    "setAttributes",
    "setDataMapper",
    "setDisabled",
    "setEmptyData",
    "setErrorBubbling",
    "setRequired",
    "setPropertyPath",
    "setMapped",
    "setByReference",
    "setInheritData",
    "setCompound",
    "setData",
    "setDataLocked",
    "setFormFactory",
    "setAction",
    "setMethod",
    "setRequestHandler",
    "setAutoInitialize",
    "setIsEmptyCallback",
    "getIterator",
    "offsetExists",
];

/// A form builder as a PHP object.
#[derive(Clone)]
pub struct BuilderObject(FormBuilderRef);

impl std::fmt::Debug for BuilderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FormBuilder")
            .field(&self.0.get_name())
            .finish()
    }
}

/// `builder` as a PHP value.
///
/// # Errors
///
/// For a builder that the form component did not make, which no value can
/// hold.
pub fn builder_value(builder: &dyn FormBuilderInterface) -> Result<Value, Error> {
    builder
        .shared()
        .map(|builder| Value::new_object(BuilderObject(builder)))
        .ok_or_else(|| {
            let message = format!("The builder \"{}\" is not shared.", builder.get_name());
            Error::from(Thrown::new("Error", message, 0))
        })
}

/// The builder that a PHP value holds ([`builder_value`]).
pub fn builder_of(value: &Value) -> Option<FormBuilderRef> {
    let object = value.as_object()?.downcast_ref::<BuilderObject>()?;
    Some(Arc::clone(&object.0))
}

impl BuilderObject {
    /// `add($child, $type, $options)`.
    fn add(&self, arguments: Arguments<'_>) -> Result<(), Error> {
        let child = arguments.get(0);
        let child = builder_of(&child).map_or_else(
            || BuilderChild::Name(arguments.text(0)),
            BuilderChild::Builder,
        );
        let type_ = arguments.optional_text(1);
        self.0
            .add(child, type_.as_deref(), arguments.array(2))
            .map(drop)
    }

    /// The methods that give something else than the builder.
    fn give(&self, name: &str, arguments: Arguments<'_>) -> Option<Result<Value, Error>> {
        let builder = &self.0;
        let value = |builder: FormBuilderRef| Value::new_object(Self(builder));
        Some(match name {
            "create" => builder
                .create(
                    &arguments.text(0),
                    arguments.optional_text(1).as_deref(),
                    arguments.array(2),
                )
                .map(value),
            "get" => builder.get(&arguments.text(0)).map(value),
            "has" | "offsetexists" => builder.has(&arguments.text(0)).map(Value::from),
            "all" | "getiterator" => builder.all().map(|children| {
                let mut all = PhpArray::new();
                for (name, child) in children {
                    all.insert(name.as_str(), value(child));
                }
                all.into()
            }),
            "count" => builder
                .count()
                .map(|count| Value::Int(i64::try_from(count).unwrap_or(i64::MAX))),
            "getform" => builder.get_form().map(|form| form_object(&form)),
            "getformconfig" => builder
                .get_form_config()
                .map(|config| config::config_value(&config)),
            _ => return None,
        })
    }

    /// The methods that give the builder.
    fn change(&self, name: &str, arguments: Arguments<'_>) -> Option<Result<(), Error>> {
        let builder = &self.0;
        let first = arguments.get(0);
        let flag = arguments.flag(0, true);
        Some(match name {
            "add" => self.add(arguments),
            "remove" => builder.remove(&arguments.text(0)),
            "addeventlistener" => self.listen(arguments),
            "addeventsubscriber" => self.subscribe(&first),
            "addviewtransformer" => transformer(&first, "addViewTransformer")
                .and_then(|own| builder.add_view_transformer(own, arguments.flag(1, false))),
            "resetviewtransformers" => builder.reset_view_transformers(),
            "addmodeltransformer" => transformer(&first, "addModelTransformer")
                .and_then(|own| builder.add_model_transformer(own, arguments.flag(1, false))),
            "resetmodeltransformers" => builder.reset_model_transformers(),
            "setattribute" => builder.set_attribute(&arguments.text(0), arguments.get(1)),
            "setattributes" => builder.set_attributes(arguments.array(0)),
            "setdatamapper" => self.set_data_mapper(&first),
            "setdisabled" => builder.set_disabled(flag),
            "setemptydata" => builder.set_empty_data(first),
            "seterrorbubbling" => builder.set_error_bubbling(flag),
            "setrequired" => builder.set_required(flag),
            "setpropertypath" => self.set_property_path(&first),
            "setmapped" => builder.set_mapped(flag),
            "setbyreference" => builder.set_by_reference(flag),
            "setinheritdata" => builder.set_inherit_data(flag),
            "setcompound" => builder.set_compound(flag),
            "setdata" => builder.set_data(first),
            "setdatalocked" => builder.set_data_locked(flag),
            "setformfactory" => builder.set_form_factory(factory_of(&first)?),
            "setaction" => builder.set_action(&arguments.text(0)),
            "setmethod" => builder.set_method(&arguments.text(0)),
            "setrequesthandler" => self.set_request_handler(&first),
            "setautoinitialize" => builder.set_auto_initialize(flag),
            "setisemptycallback" => builder.set_is_empty_callback(Callable::from_value(&first)),
            _ => return None,
        })
    }

    /// `addEventListener($eventName, $listener, $priority)`.
    fn listen(&self, arguments: Arguments<'_>) -> Result<(), Error> {
        let listener = arguments.get(1);
        let callable = Callable::from_value(&listener).ok_or_else(|| {
            let method = format!("{CONFIG_BUILDER}::addEventListener");
            type_error(&method, (1, "listener"), "callable", &listener)
        })?;
        self.0.add_event_listener(
            &arguments.text(0),
            event::listener(callable),
            arguments.integer(2).unwrap_or_default(),
        )
    }

    /// `addEventSubscriber($subscriber)`.
    fn subscribe(&self, subscriber: &Value) -> Result<(), Error> {
        if event::subscribe(&*self.0, subscriber)? {
            return Ok(());
        }
        let method = format!("{CONFIG_BUILDER}::addEventSubscriber");
        let interface = "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
        Err(type_error(&method, (0, "subscriber"), interface, subscriber).into())
    }

    /// `setDataMapper($dataMapper)`.
    fn set_data_mapper(&self, mapper: &Value) -> Result<(), Error> {
        if mapper.is_null() {
            return self.0.set_data_mapper(None);
        }
        let own = mapper_of(mapper).ok_or_else(|| {
            let method = format!("{CONFIG_BUILDER}::setDataMapper");
            type_error(&method, (0, "dataMapper"), &format!("?{MAPPER}"), mapper)
        })?;
        self.0.set_data_mapper(Some(own))
    }

    /// `setRequestHandler($requestHandler)`.
    fn set_request_handler(&self, handler: &Value) -> Result<(), Error> {
        let own = request_handler_of(handler).ok_or_else(|| {
            let method = format!("{CONFIG_BUILDER}::setRequestHandler");
            type_error(&method, (0, "requestHandler"), HANDLER, handler)
        })?;
        self.0.set_request_handler(own)
    }

    /// `setPropertyPath($propertyPath)`.
    fn set_property_path(&self, path: &Value) -> Result<(), Error> {
        let known = path
            .as_object()
            .and_then(|path| path.downcast_ref::<PropertyPath>().cloned());
        let path = match known {
            Some(path) => Some(path),
            None => Arguments(std::slice::from_ref(path))
                .optional_text(0)
                .map(|path| PropertyPath::new(&path))
                .transpose()
                .map_err(|error| Error::from(error.to_thrown()))?,
        };
        self.0.set_property_path(path)
    }
}

/// The transformer of an argument.
fn transformer(value: &Value, method: &str) -> Result<DataTransformerRef, Error> {
    transformer_of(value).ok_or_else(|| {
        let method = format!("{CONFIG_BUILDER}::{method}");
        let name = if method.ends_with("addViewTransformer") {
            "viewTransformer"
        } else {
            "modelTransformer"
        };
        type_error(&method, (0, name), TRANSFORMER, value).into()
    })
}

impl PhpObject for BuilderObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            class,
            &[
                INTERFACE,
                config::INTERFACE,
                "Symfony\\Component\\Form\\FormConfigBuilderInterface",
                "Symfony\\Component\\Form\\FormConfigBuilder",
                "Traversable",
                "IteratorAggregate",
                "Countable",
            ],
        )
    }

    fn methods(&self) -> Vec<String> {
        METHODS
            .iter()
            .chain(&config::METHODS)
            .map(|&method| method.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        let arguments = Arguments(arguments);
        let method = name.to_ascii_lowercase();
        let called = self.give(&method, arguments).or_else(|| {
            let changed = self.change(&method, arguments)?;
            Some(changed.map(|()| Value::new_object(self.clone())))
        });
        match called {
            Some(called) => Some(called.map_err(|error| error.to_thrown())),
            None => config::read(&*self.0, name, arguments),
        }
    }
}
