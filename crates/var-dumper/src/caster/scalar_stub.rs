//! Port of Symfony\Component\VarDumper\Caster\ScalarStub.php: a scalar
//! dumped as a "default" scalar.
//!
//! Upstream: symfony/var-dumper Caster/ScalarStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new ScalarStub($value)`.
pub fn new(value: Value) -> Arc<StubObject> {
    StubObject::new(
        Kind::ScalarStub,
        Stub {
            value,
            ..Stub::default()
        },
    )
}
