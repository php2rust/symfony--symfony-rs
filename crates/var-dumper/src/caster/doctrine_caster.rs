//! Port of Symfony\Component\VarDumper\Caster\DoctrineCaster.php: Doctrine
//! proxies and `PersistentCollection`s, by class name (the objects come
//! from the Doctrine ports, which this crate does not depend on).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/DoctrineCaster.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::cut_stub;
use crate::cloner::stub::Stub;

/// `castCommonProxy()`: leaves out `__cloner__` and `__initializer__`.
pub fn cast_common_proxy(
    _proxy: &Value,
    mut a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> PhpArray {
    for k in ["__cloner__", "__initializer__"] {
        if a.remove(&Key::from(k)).is_some() {
            stub.cut += 1;
        }
    }
    a
}

/// `castOrmProxy()`: leaves out `Proxy`'s `_entityPersister` and
/// `_identifier`.
pub fn cast_orm_proxy(
    _proxy: &Value,
    mut a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> PhpArray {
    for k in ["_entityPersister", "_identifier"] {
        let key = Key::from_bytes(format!("\0Doctrine\\ORM\\Proxy\\Proxy\0{k}").as_bytes());
        if a.remove(&key).is_some() {
            stub.cut += 1;
        }
    }
    a
}

/// `castPersistentCollection()`: `snapshot`, `association` and
/// `typeClass` as `CutStub`s.
pub fn cast_persistent_collection(
    _coll: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> PhpArray {
    for k in ["snapshot", "association", "typeClass"] {
        let key = Key::from_bytes(format!("\0Doctrine\\ORM\\PersistentCollection\0{k}").as_bytes());
        if let Some(v) = a.get(&key).cloned() {
            a.insert(key, cut_stub::new(&v).to_value());
        }
    }
    a
}
