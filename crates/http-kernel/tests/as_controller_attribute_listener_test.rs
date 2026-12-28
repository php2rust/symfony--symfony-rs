//! Port of Symfony\Component\HttpKernel\Tests\Attribute\AsControllerAttributeListenerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Attribute/AsControllerAttributeListenerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_kernel::as_controller_attribute_listener::{
    as_controller_attribute_listener, from_arguments,
};
use php2rs_rustfony_http_kernel::event::ControllerArgumentsEvent;
use php2rs_rustfony_http_kernel::http_kernel::KernelEvents;

#[test]
fn testTheKernelEventIsAliasedAndSuffixedWithTheAttributeClass() {
    let attribute = as_controller_attribute_listener(ControllerArgumentsEvent::CLASS, "stdClass");

    assert_eq!(
        Some(format!("{}.stdClass", KernelEvents::CONTROLLER_ARGUMENTS)),
        attribute.event
    );
    assert_eq!(None, attribute.priority);
}

#[test]
fn testBeforeAndAfterReachTheParentAttribute() {
    let after = Value::Array(PhpArray::list([Value::string("ArrayObject")]));
    let attribute = from_arguments(&PhpArray::list([
        Value::string(KernelEvents::VIEW),
        Value::string("stdClass"),
        Value::string("onView"),
        Value::Int(5),
        Value::string("app.first"),
        after.clone(),
    ]))
    .unwrap();

    assert_eq!(Some("onView"), attribute.method.as_deref());
    assert_eq!(Some(5), attribute.priority);
    assert_eq!(Value::string("app.first"), attribute.before);
    assert_eq!(after, attribute.after);
}
