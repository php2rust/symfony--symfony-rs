//! Port of Symfony\Component\VarDumper\Caster\UninitializedStub.php: a
//! declared property that holds no value yet.
//!
//! Upstream: symfony/var-dumper Caster/UninitializedStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::PropertyInfo;

use super::const_stub;
use crate::cloner::stub::{Kind, StubObject};

/// `new UninitializedStub($property)`: `?` and the property's type.
pub fn new(property: &PropertyInfo) -> Arc<StubObject> {
    let name = property
        .ty
        .as_ref()
        .map_or_else(|| "?".to_owned(), |ty| format!("? {ty}"));
    StubObject::new(
        Kind::UninitializedStub,
        const_stub::stub(&name, Some(Value::from("Uninitialized property"))),
    )
}
