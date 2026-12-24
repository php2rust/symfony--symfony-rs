//! Port of Symfony\Component\VarDumper\Caster\VirtualStub.php: a virtual
//! property (PHP 8.4 hooks without a backing value).
//!
//! Upstream: symfony/var-dumper Caster/VirtualStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::PropertyInfo;

use super::const_stub;
use crate::cloner::stub::{Kind, StubObject};

/// `new VirtualStub($property)`: `~` and the property's type.
pub fn new(property: &PropertyInfo) -> Arc<StubObject> {
    let name = property
        .ty
        .as_ref()
        .map_or_else(|| "~".to_owned(), |ty| format!("~ {ty}"));
    let mut stub = const_stub::stub(&name, Some(Value::from("Virtual property")));
    stub.attr.insert("virtual", Value::Bool(true));
    StubObject::new(Kind::VirtualStub, stub)
}
