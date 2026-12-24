//! Port of Symfony\Component\VarDumper\Caster\CutArrayStub.php: an array
//! cut but for some keys.
//!
//! Upstream: symfony/var-dumper Caster/CutArrayStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::cut_stub;
use crate::cloner::stub::{Kind, StubObject};

/// `new CutArrayStub($value, $preservedKeys)`.
pub fn new(value: &PhpArray, preserved_keys: &[Key]) -> Arc<StubObject> {
    let mut stub = cut_stub::stub(&Value::Array(value.clone()));
    let mut preserved = PhpArray::new();
    for (k, v) in value.iter() {
        if preserved_keys.contains(k) {
            preserved.insert(k.clone(), v.clone());
        }
    }
    stub.cut -= i64::try_from(preserved.len()).unwrap_or(i64::MAX);
    StubObject::new(Kind::CutArrayStub(preserved), stub)
}
