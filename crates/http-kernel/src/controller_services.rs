//! Controllers that are container services: a controller as a PHP object
//! ([`ControllerObject`]), its class in the program that the controller
//! resolver reads ([`class()`]), and the classes that the installed packages
//! add to an application's program ([`install`], [`with_installed`]). PHP
//! finds such a class with its autoloader.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use crate::controller::{Controller, ControllerResult, Parameter, as_request};
use crate::controller_resolver::{Class, ClassRegistry, Method};
use crate::exception::{PhpClass, PhpException, Throwable};

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// The function that makes the class of each controller, by name.
type Installed = BTreeMap<&'static str, fn() -> Class>;

/// The controller classes of the installed packages, by name.
static INSTALLED: Mutex<Installed> = Mutex::new(BTreeMap::new());

/// Adds the controller class `name` of a package to every program that
/// [`with_installed`] completes.
pub fn install(name: &'static str, class: fn() -> Class) {
    INSTALLED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name, class);
}

/// `classes` with the installed controller classes; a class that the
/// program declares itself stays.
#[must_use]
pub fn with_installed(mut classes: Arc<ClassRegistry>) -> Arc<ClassRegistry> {
    let installed = INSTALLED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    for (name, class) in installed {
        if classes.class(name.as_bytes()).is_none() {
            // The class has no parent and no interface that could miss.
            let _ = Arc::make_mut(&mut classes).declare_class(class());
        }
    }
    classes
}

/// A controller as a PHP object.
#[derive(Debug)]
pub struct ControllerObject<T> {
    /// The class name.
    pub class: &'static str,
    /// The controller.
    pub controller: T,
}

impl<T: Debug + Send + Sync + 'static> PhpObject for ControllerObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// An action of the controller `T`.
pub struct Action<T> {
    /// The method's name.
    pub name: &'static str,
    /// Its parameters.
    pub parameters: Vec<Parameter>,
    /// Its body.
    pub run: fn(&T, &[Value]) -> Result<Response, Throwable>,
}

/// The class `name` with its `actions`, called on the service, a
/// [`ControllerObject`].
#[must_use]
pub fn class<T: Debug + Send + Sync + 'static>(
    name: &'static str,
    actions: Vec<Action<T>>,
) -> Class {
    class_of(name, actions, |this| {
        let object = this.as_object()?.downcast_ref::<ControllerObject<T>>()?;
        Some(&object.controller)
    })
}

/// The class `name` with its `actions`, called on the controller that `of`
/// finds in the service.
#[must_use]
pub fn class_of<T: 'static>(
    name: &'static str,
    actions: Vec<Action<T>>,
    of: fn(&Value) -> Option<&T>,
) -> Class {
    actions.into_iter().fold(Class::new(name), |class, action| {
        let method = format!("{name}::{}", action.name);
        let message = format!("Non-static method {method}() cannot be called statically");
        let without_object = Controller::new(move |_| {
            Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
        })
        .with_name(&method)
        .with_parameters(action.parameters);
        let run = action.run;
        class.with_method(Method::new(action.name, without_object).with_this(
            move |this, arguments| {
                let controller = of(this).ok_or_else(|| {
                    let message = format!("Call to undefined method {method}()");
                    PhpException::new(PhpClass::Error, message).throwable()
                })?;
                let response = run(controller, arguments)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            },
        ))
    })
}

/// A `Request $request` parameter.
#[must_use]
pub fn request() -> Parameter {
    Parameter::new("request").typed(REQUEST)
}

/// A `bool $name = false` parameter.
#[must_use]
pub fn flag(name: &str) -> Parameter {
    Parameter::new(name)
        .typed("bool")
        .with_default(Value::Bool(false))
}

/// A `?$ty $name = null` parameter.
#[must_use]
pub fn optional(name: &str, ty: &str) -> Parameter {
    Parameter::new(name)
        .typed(ty)
        .nullable()
        .with_default(Value::Null)
}

/// An argument that is not null.
#[must_use]
pub fn given(arguments: &[Value], position: usize) -> Option<&Value> {
    arguments.get(position).filter(|value| !value.is_null())
}

/// Whether an argument is given and truthy.
#[must_use]
pub fn is_true(arguments: &[Value], position: usize) -> bool {
    given(arguments, position).is_some_and(Value::is_truthy)
}

/// An argument as an integer, if it is not null.
#[must_use]
pub fn int(arguments: &[Value], position: usize) -> Option<i64> {
    given(arguments, position).map(php2rs_compatibility_tools::value::ops::to_int)
}

/// An argument as a string, if it is not null.
#[must_use]
pub fn string(arguments: &[Value], position: usize) -> Option<String> {
    let value = given(arguments, position)?.to_php_string()?;
    Some(value.to_string_lossy().into_owned())
}

/// An argument as an array, empty when it is none.
#[must_use]
pub fn array(arguments: &[Value], position: usize) -> PhpArray {
    given(arguments, position)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The `$request` argument of an action.
///
/// # Errors
///
/// `\TypeError` when the first argument is no request.
pub fn request_of(arguments: &[Value]) -> Result<RequestHandle, Throwable> {
    arguments.first().and_then(as_request).ok_or_else(|| {
        let message = format!("Argument #1 ($request) must be of type {REQUEST}");
        PhpException::new(PhpClass::TypeError, message).throwable()
    })
}
