//! Port of Symfony\Component\VarDumper\Caster\CurlCaster.php: the
//! `curl_getinfo()` of a `CurlHandle`, each key as a virtual property.
//!
//! `curl_getinfo()` is the function a crate with curl handles installs
//! ([`set_curl_getinfo`]; symfony-http-client's `curl_handle`). Without
//! one, a `CurlHandle` is dumped with its properties only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/CurlCaster.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use super::caster::Caster;
use crate::cloner::stub::Stub;

/// `curl_getinfo($handle)`: `None` for an object that is not a handle.
pub type CurlGetinfo = Arc<dyn Fn(&Object) -> Option<PhpArray> + Send + Sync>;

static CURL_GETINFO: Mutex<Option<CurlGetinfo>> = Mutex::new(None);

/// Installs `curl_getinfo()`; `None` removes it.
pub fn set_curl_getinfo(getinfo: Option<CurlGetinfo>) {
    *CURL_GETINFO.lock().unwrap_or_else(PoisonError::into_inner) = getinfo;
}

/// `castCurl()`.
pub fn cast_curl(
    h: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> PhpArray {
    let getinfo = CURL_GETINFO
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let (Some(h), Some(getinfo)) = (h.as_object(), getinfo)
        && let Some(info) = getinfo(h)
    {
        for (key, value) in info.iter() {
            let mut name = Caster::PREFIX_VIRTUAL.as_bytes().to_vec();
            name.extend_from_slice(crate::string(&Value::from(key.clone())).as_bytes());
            a.insert(
                php2rs_compatibility_tools::value::Key::from_bytes(&name),
                value.clone(),
            );
        }
    }
    a
}
