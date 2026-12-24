//! Port of Symfony\Component\VarDumper\Caster\OpenSSLCaster.php (feature
//! `openssl`): `castOpensslAsymmetricKey()` and `castOpensslCsr()` for
//! [`crate::ext::openssl`]'s objects. `castOpensslX509()` is not ported:
//! there is no `OpenSSLCertificate` object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/OpenSSLCaster.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::caster::Caster;
use crate::cloner::stub::Stub;
use crate::ext::openssl::{OpenSslAsymmetricKey, OpenSslCsr};

fn virtual_key(key: &Key) -> Key {
    let mut name = Caster::PREFIX_VIRTUAL.as_bytes().to_vec();
    name.extend_from_slice(crate::string(&Value::from(key.clone())).as_bytes());
    Key::from_bytes(&name)
}

/// `castOpensslAsymmetricKey()`: the key's details but `rsa` (binary
/// data).
///
/// # Errors
///
/// What `openssl_pkey_get_details()` threw.
pub fn cast_openssl_asymmetric_key(
    key: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    if let Some(key) = key
        .as_object()
        .and_then(|o| o.downcast_ref::<OpenSslAsymmetricKey>())
    {
        for (k, v) in key.get_details()?.iter() {
            a.insert(virtual_key(k), v.clone());
        }
        a.remove(&virtual_key(&Key::from("rsa")));
    }
    Ok(a)
}

/// `castOpensslCsr()`: the subject with long names.
///
/// # Errors
///
/// What `openssl_csr_get_subject()` threw.
pub fn cast_openssl_csr(
    csr: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    if let Some(csr) = csr.as_object().and_then(|o| o.downcast_ref::<OpenSslCsr>()) {
        for (k, v) in csr.get_subject(false)?.iter() {
            a.insert(virtual_key(k), v.clone());
        }
    }
    Ok(a)
}
