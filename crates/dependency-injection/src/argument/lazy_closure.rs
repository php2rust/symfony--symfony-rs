//! Port of Symfony\Component\DependencyInjection\Argument\LazyClosure.php:
//! the run-time half, a holder whose `service` property is created on
//! first read.
//!
//! `getCode()` is [`ContainerBuilder::lazy_closure`](crate::ContainerBuilder::lazy_closure)
//! for a builder, and [`evaluate_code`] for a compiled container (the
//! code `PhpDumper` writes, evaluated when the service is created): its
//! checks run there, so an invalid callable fails when the service is
//! first got, not when the container is compiled.
//! A string the initializer gives is a class name: the service is
//! `newInstanceWithoutConstructor()` of that class in the
//! [`current_class_registry()`], or of the class alone outside a
//! creation.
//!
//! Upstream: symfony/dependency-injection Argument/LazyClosure.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::class_metadata::{
    ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, current_class_registry,
    with_class_registry,
};
use crate::exception::{Error, Result};
use crate::object::{downcast, object_value};
use crate::service_creator::new_instance_without_constructor;

/// The `$initializer` closure.
type Initializer = Box<dyn Fn() -> Result<Value> + Send>;

enum State {
    /// `$initializer` is set.
    Pending(Initializer),
    /// `$service` is set.
    Ready(Value),
}

/// `LazyClosure`.
pub struct LazyClosure {
    state: Mutex<State>,
}

impl std::fmt::Debug for LazyClosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyClosure").finish_non_exhaustive()
    }
}

impl LazyClosure {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Argument\\LazyClosure";

    /// `new LazyClosure($initializer)`.
    pub fn new(initializer: impl Fn() -> Result<Value> + Send + 'static) -> Self {
        Self {
            state: Mutex::new(State::Pending(Box::new(initializer))),
        }
    }

    /// `$closure->$name` (`__get()`): only `service` can be read.
    pub fn get(&self, name: &str) -> Result<Value> {
        if name != "service" {
            return Err(Error::invalid_argument(format!(
                "Cannot read property \"{name}\" from a lazy closure."
            )));
        }
        self.service()
    }

    /// `$closure->service`: the service, created on the first read. An
    /// initializer that throws stays, for the next read.
    pub fn service(&self) -> Result<Value> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let service = match &*state {
            State::Ready(service) => return Ok(service.clone()),
            State::Pending(initializer) => match initializer()? {
                Value::String(class) => {
                    let class = class.to_string_lossy().into_owned();
                    let reflected = current_class_registry()
                        .and_then(|registry| registry.class(&class))
                        .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone());
                    new_instance_without_constructor(&reflected)
                }
                service => service,
            },
        };
        *state = State::Ready(service.clone());
        Ok(service)
    }

    pub fn from_value(value: &Value) -> Option<&Self> {
        downcast::<Self>(value)
    }
}

impl PhpObject for LazyClosure {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The `service` property once it is set; the private `$initializer`
    /// closure is not listed.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        if let State::Ready(service) = &*self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            properties.insert("service", service.clone());
        }
        properties
    }
}

/// The checks of `getCode()` for a `Closure`: the method of the target's
/// class, or why there is none. `for_id` is ` for service "id"`.
pub(crate) fn check_callable(
    classes: &ClassRegistry,
    reflected: Option<&ClassMetadata>,
    class: Option<&str>,
    method: &str,
    for_id: &str,
) -> Result<MethodMetadata> {
    let Some(reflected) = reflected else {
        return Err(Error::runtime(format!(
            "Cannot create lazy closure{for_id} because class \"{}\" cannot be found.",
            class.unwrap_or_default()
        )));
    };
    if let Some((_, found)) = classes.find_method(reflected, method) {
        return Ok(found);
    }
    let hint = if classes.find_method(reflected, "__call").is_some() {
        " A lazy closure cannot forward calls to \"__call()\": if it comes from \"#[AutowireCallable]\" or \"#[AutowireMethodOf]\", pass \"lazy: false\" to create it eagerly."
    } else {
        ""
    };
    Err(Error::runtime(format!(
        "Cannot create lazy closure{for_id} because method \"{}::{method}()\" does not exist.{hint}",
        reflected.name
    )))
}

/// `eval(LazyClosure::getCode($initializer, [$target, $method], $class,
/// $container, $id))` for a compiled container: a closure (`$class` is
/// `Closure`; `target_class` is the target's class) with the method's
/// parameters, or an object of the one-method `$class` interface. Both
/// call `$method` of `$this->service`, the service `initializer` gives
/// on the first call.
pub fn evaluate_code(
    classes: &Arc<ClassRegistry>,
    class: &str,
    target_class: Option<&str>,
    method: &str,
    id: Option<&str>,
    initializer: impl Fn() -> Result<Value> + Send + 'static,
) -> Result<Value> {
    let for_id = id.map_or_else(String::new, |id| format!(" for service \"{id}\""));
    let lazy = Arc::new(LazyClosure::new(initializer));
    let call = {
        let classes = Arc::clone(classes);
        let method = method.to_owned();
        move |arguments: &[Value]| {
            let service = with_class_registry(&classes, || lazy.service())?;
            crate::service_object::call_method(&service, &method, arguments)
        }
    };
    if class == "Closure" {
        let reflected = check_callable(
            classes,
            target_class.and_then(|c| classes.class(c)).as_deref(),
            target_class,
            method,
            &for_id,
        )?;
        return Ok(Value::new_object(
            crate::closure::Closure::new(call).with_parameters(reflected.parameters),
        ));
    }
    let Some(interface) = classes
        .class(class)
        .filter(|r| r.kind == ClassKind::Interface)
    else {
        return Err(Error::runtime(format!(
            "Cannot create adapter{for_id} because \"{class}\" is not an interface."
        )));
    };
    let mut interfaces = vec![interface.name.clone()];
    interfaces.extend(classes.interface_names(&interface));
    let mut methods: Vec<String> = Vec::new();
    for name in &interfaces {
        let declared = if name == &interface.name {
            Some(Arc::clone(&interface))
        } else {
            classes.class(name)
        };
        for m in declared.iter().flat_map(|c| c.methods.iter()) {
            if !methods.iter().any(|n| n.eq_ignore_ascii_case(&m.name)) {
                methods.push(m.name.clone());
            }
        }
    }
    let [interface_method] = <[String; 1]>::try_from(methods).map_err(|_| {
        Error::runtime(format!(
            "Cannot create adapter{for_id} because interface \"{class}\" doesn't have exactly one method."
        ))
    })?;
    let mut adapter = crate::service_object::ServiceObject::new(interface.name.clone());
    for name in interfaces {
        adapter = adapter.implements(name);
    }
    Ok(adapter
        .method(interface_method, move |_, arguments| call(arguments))
        .into_value())
}

impl From<LazyClosure> for Value {
    fn from(closure: LazyClosure) -> Self {
        object_value(closure)
    }
}
