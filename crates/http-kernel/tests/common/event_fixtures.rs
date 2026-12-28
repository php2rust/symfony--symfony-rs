//! What the controller event tests share: `TestHttpKernel` (a stub
//! kernel: the events only hold it), the `AttributeController` fixture
//! and its attributes (`Bar`, `Baz`; `Undefined` is not a class, so it is
//! never instantiated), and a mock `ExpressionLanguage` that records its
//! `evaluate()` calls.
//!
//! Upstream: symfony/http-kernel Tests/TestHttpKernel.php Tests/Fixtures/Controller/AttributeController.php Tests/Fixtures/Attribute/Bar.php Tests/Fixtures/Attribute/Baz.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::{Closure, GenericObject};
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use php2rs_rustfony_http_kernel::event::ExpressionEvaluator;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

pub const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

pub const ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\AttributeController";
pub const BAR: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Bar";
pub const BAZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Baz";

/// `new TestHttpKernel()`.
struct TestHttpKernel;

impl HttpKernelInterface for TestHttpKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

pub fn kernel() -> KernelRef {
    Arc::new(TestHttpKernel)
}

/// `new Request()`.
pub fn request() -> RequestHandle {
    Handle::new(Request::default())
}

/// `new Bar($foo)`, with `value` as `$foo`.
pub fn bar(value: &str) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("foo", Value::string(value));
    Value::new_object(GenericObject::new(BAR, properties))
}

/// `new Baz()`.
pub fn baz() -> Value {
    Value::new_object(GenericObject::new(BAZ, PhpArray::new()))
}

/// `new AttributeController()`.
pub fn attribute_controller() -> Value {
    Value::new_object(GenericObject::new(ATTRIBUTE_CONTROLLER, PhpArray::new()))
}

/// A controller with its PHP callable; `__invoke` (or a closure declared
/// with the same attributes) has `#[Bar('class')]` from the class and
/// `#[Bar('method'), Baz]` of its own.
pub fn controller(callable: Value, invoke: bool) -> Controller {
    let controller =
        Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_callable(callable);
    if invoke {
        controller.with_attributes([bar("class"), bar("method"), baz()])
    } else {
        controller
    }
}

/// `[new AttributeController(), $method]`.
pub fn method_callable(object: &Value, method: &str) -> Value {
    Value::Array(PhpArray::list([object.clone(), Value::string(method)]))
}

/// `[new AttributeController(), 'action']`: the `string $baz` parameter.
pub fn action(object: &Value) -> Controller {
    controller(method_callable(object, "action"), false).with_parameters([
        php2rs_rustfony_http_kernel::controller::Parameter::new("baz").typed("string"),
    ])
}

/// `static function () {}`.
pub fn empty_closure() -> Controller {
    controller(Closure::object(|_| Value::Null), false)
}

/// `$this->createMock(ExpressionLanguage::class)` with `evaluate()`
/// returning `returns`; the calls it got.
pub struct MockExpressionLanguage {
    returns: Value,
    pub calls: Mutex<Vec<(Expression, PhpArray)>>,
}

impl MockExpressionLanguage {
    pub fn new(returns: Value) -> Self {
        Self {
            returns,
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn calls(&self) -> Vec<(Expression, PhpArray)> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ExpressionEvaluator for MockExpressionLanguage {
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Throwable> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((expression.clone(), values.clone()));
        Ok(self.returns.clone())
    }
}

/// `->expects($this->once())->with(new Expression($expression),
/// ['request' => $request, 'args' => $args, 'this' => $this])`: one
/// call, the same request and controller object, equal arguments.
pub fn called_once_with(
    mock: &MockExpressionLanguage,
    expression: &str,
    request: &RequestHandle,
    args: &PhpArray,
    this: &Value,
) -> bool {
    let calls = mock.calls();
    let [(called, values)] = calls.as_slice() else {
        return false;
    };
    let get = |name: &str| {
        values
            .get(&php2rs_compatibility_tools::value::Key::from(name))
            .cloned()
    };
    *called == Expression::new(expression)
        && values.len() == 3
        && get("request")
            .and_then(|r| php2rs_rustfony_http_kernel::controller::as_request(&r))
            .is_some_and(|r| r.same(request))
        && get("args").is_some_and(|a| a == Value::Array(args.clone()))
        && get("this").is_some_and(|t| t.identical(this))
}

/// `assertEquals($expected, $actual)`.
pub fn equals(expected: &Value, actual: &Value) -> bool {
    php2rs_compatibility_tools::value::compare::loose_equals(expected, actual)
}

/// `$value instanceof $class` for a fixture object (its own class too).
pub fn is_a(value: Option<&Value>, class: &str) -> bool {
    value
        .and_then(Value::as_object)
        .is_some_and(|o| o.class() == class || o.instance_of(class))
}
