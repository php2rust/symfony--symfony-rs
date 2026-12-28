//! The controllers' classes as the controller resolver calls them
//! (`web_profiler.controller.profiler::panelAction`): each public action
//! with its parameters, for the argument resolver, run on the service
//! object the container made ([`ServiceObject`]).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};

use super::{ExceptionPanelController, ProfilerController, RouterController};
use crate::services::{EXCEPTION_PANEL_CONTROLLER, ROUTER_CONTROLLER, ServiceObject};

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// A parameter of an action.
#[derive(Clone, Copy)]
enum Param {
    /// `Request $request`.
    Request,
    /// `string $name`.
    String(&'static str),
    /// `?string $name = null`.
    OptionalString(&'static str),
}

impl Param {
    fn parameter(self) -> Parameter {
        match self {
            Self::Request => Parameter::new("request").typed(REQUEST),
            Self::String(name) => Parameter::new(name).typed("string"),
            Self::OptionalString(name) => Parameter::new(name)
                .typed("string")
                .nullable()
                .with_default(Value::Null),
        }
    }
}

/// The arguments the resolver gave an action.
struct Arguments<'a> {
    method: String,
    values: &'a [Value],
}

impl Arguments<'_> {
    fn type_error(&self, i: usize, name: &str, type_name: &str) -> Throwable {
        PhpException::new(
            PhpClass::TypeError,
            format!(
                "{}(): Argument #{} (${name}) must be of type {type_name}",
                self.method,
                i + 1
            ),
        )
        .throwable()
    }

    fn request(&self, i: usize) -> Result<RequestHandle, Throwable> {
        self.values
            .get(i)
            .and_then(as_request)
            .ok_or_else(|| self.type_error(i, "request", REQUEST))
    }

    fn string(&self, i: usize, name: &str) -> Result<String, Throwable> {
        self.values
            .get(i)
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .ok_or_else(|| self.type_error(i, name, "string"))
    }

    fn optional_string(&self, i: usize) -> Option<String> {
        self.values
            .get(i)
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
    }
}

type Body<T> = fn(&T, &Arguments<'_>) -> Result<Response, Throwable>;

/// The action `name` of `class`, on the service object of `T`.
fn action<T: Send + Sync + 'static>(
    class: &'static str,
    name: &'static str,
    params: &[Param],
    body: Body<T>,
) -> Method {
    let method = format!("{class}::{name}");
    let message = format!("Non-static method {method}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&method)
    .with_parameters(params.iter().map(|p| p.parameter()));
    Method::new(name, unbound).with_this(move |this, values| {
        let controller: Arc<T> = ServiceObject::<T>::of(this).ok_or_else(|| {
            PhpException::new(
                PhpClass::Error,
                format!("Call to undefined method {}::{name}()", this.debug_type()),
            )
            .throwable()
        })?;
        let response = body(
            &controller,
            &Arguments {
                method: method.clone(),
                values,
            },
        )?;
        Ok(ControllerResult::Response(Handle::new(response)))
    })
}

/// Declares the classes of `ProfilerController`, `RouterController` and
/// `ExceptionPanelController` in `classes`.
///
/// # Errors
///
/// A class of the same name is declared already.
pub fn declare_classes(
    classes: &mut ClassRegistry,
) -> Result<(), symfony_http_kernel::controller_resolver::DeclarationError> {
    use Param::{OptionalString, Request, String as Str};

    let profiler = super::profiler_controller::CLASS;
    let p: &[(&'static str, &[Param], Body<ProfilerController>)] = &[
        ("homeAction", &[], |c, _| c.home_action()),
        ("panelAction", &[Request, Str("token")], |c, a| {
            c.panel_action(&a.request(0)?, &a.string(1, "token")?)
        }),
        (
            "toolbarAction",
            &[Request, OptionalString("token")],
            |c, a| c.toolbar_action(&a.request(0)?, a.optional_string(1).as_deref()),
        ),
        ("toolbarStylesheetAction", &[], |c, _| {
            c.toolbar_stylesheet_action()
        }),
        ("searchBarAction", &[Request], |c, a| {
            c.search_bar_action(&a.request(0)?)
        }),
        ("searchResultsAction", &[Request, Str("token")], |c, a| {
            c.search_results_action(&a.request(0)?, &a.string(1, "token")?)
        }),
        ("searchAction", &[Request], |c, a| {
            c.search_action(&a.request(0)?)
        }),
        ("phpinfoAction", &[], |c, _| c.phpinfo_action()),
        ("xdebugAction", &[], |c, _| c.xdebug_action()),
        ("fontAction", &[Str("fontName")], |c, a| {
            c.font_action(&a.string(0, "fontName")?)
        }),
        ("openAction", &[Request], |c, a| {
            c.open_action(&a.request(0)?)
        }),
    ];
    let mut class = Class::new(profiler);
    for &(name, params, body) in p {
        class = class.with_method(action(profiler, name, params, body));
    }
    classes.declare_class(class)?;

    let router: Body<RouterController> = |c, a| c.panel_action(&a.string(0, "token")?);
    classes.declare_class(Class::new(ROUTER_CONTROLLER).with_method(action(
        ROUTER_CONTROLLER,
        "panelAction",
        &[Str("token")],
        router,
    )))?;

    let body: Body<ExceptionPanelController> = |c, a| c.body(&a.string(0, "token")?);
    let stylesheet: Body<ExceptionPanelController> = |c, _| c.stylesheet();
    let javascript: Body<ExceptionPanelController> = |c, _| c.javascript();
    classes.declare_class(
        Class::new(EXCEPTION_PANEL_CONTROLLER)
            .with_method(action(
                EXCEPTION_PANEL_CONTROLLER,
                "body",
                &[Str("token")],
                body,
            ))
            .with_method(action(
                EXCEPTION_PANEL_CONTROLLER,
                "stylesheet",
                &[],
                stylesheet,
            ))
            .with_method(action(
                EXCEPTION_PANEL_CONTROLLER,
                "javascript",
                &[],
                javascript,
            )),
    )?;
    Ok(())
}
