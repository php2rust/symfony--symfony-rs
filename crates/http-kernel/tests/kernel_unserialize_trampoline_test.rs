//! Port of KernelUnserializeTrampolineTest.php: `unserialize()` of a
//! kernel whose `environment` is a `\Stringable` object throws
//! `BadMethodCallException` before the object's `__toString()` runs.
//! `KernelWithoutBundles` is an allowed class whose constructor is the
//! kernel's `__unserialize()`.
//!
//! Upstream: symfony/http-kernel Tests/KernelUnserializeTrampolineTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::exception::to_thrown;

use crate::kernel_test::unserialize_kernel_without_bundles;

const KERNEL_WITHOUT_BUNDLES: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\KernelWithoutBundles";
const GADGET: &str = "Symfony\\Component\\HttpKernel\\Tests\\KernelUnserializeTrampolineGadget";

/// `KernelUnserializeTrampolineGadget::$fired`.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `KernelUnserializeTrampolineGadget`: `__toString()` sets `$fired`.
#[derive(Debug)]
struct Gadget;

impl PhpObject for Gadget {
    fn class(&self) -> &str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        FIRED.store(true, Ordering::SeqCst);
        Some(PhpString::from(""))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[test]
fn testUnserializeRejectsStringableTrampoline() {
    let class = KERNEL_WITHOUT_BUNDLES;
    let data = [
        ("environment", Value::new_object(Gadget)),
        ("debug", Value::Bool(true)),
    ];

    let mut payload = format!("O:{}:\"{class}\":{}:{{", class.len(), data.len()).into_bytes();
    for (key, value) in &data {
        payload.extend_from_slice(serialize(&Value::from(*key)).as_bytes());
        payload.extend_from_slice(serialize(value).as_bytes());
    }
    payload.push(b'}');

    FIRED.store(false, Ordering::SeqCst);

    let mut classes = Classes::new();
    classes.allow_with_try(
        KERNEL_WITHOUT_BUNDLES,
        Arc::new(|properties| unserialize_kernel_without_bundles(&properties).map_err(to_thrown)),
    );
    classes.allow_with(GADGET, Arc::new(|_| Arc::new(Gadget)));
    let result = Unserializer::new(&classes, &Registry::empty()).unserialize(&payload);
    match result {
        Err(e) => assert_eq!("BadMethodCallException", e.class, "{e:?}"),
        Ok(value) => panic!("Expected BadMethodCallException, got {value:?}"),
    }

    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}
