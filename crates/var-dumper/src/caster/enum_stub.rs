//! Port of Symfony\Component\VarDumper\Caster\EnumStub.php: an array
//! shown as the properties of a nameless object.
//!
//! Upstream: symfony/var-dumper Caster/EnumStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new EnumStub($values, $dumpKeys)`.
pub fn new(values: PhpArray, dump_keys: bool) -> Arc<StubObject> {
    StubObject::new(
        Kind::EnumStub(dump_keys),
        Stub {
            value: Value::Array(values),
            ..Stub::default()
        },
    )
}
