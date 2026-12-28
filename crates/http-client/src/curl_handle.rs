//! ext/curl's `CurlHandle` as a PHP object: `curl_init($url)` and
//! `curl_getinfo($handle)` of a handle that has not run a transfer, with
//! the keys and rules of [`crate::response::curl_response::curl_getinfo`]
//! (what `CurlResponse` reports). `capath` and `cainfo` are the options
//! set on the handle (none here): libcurl's built-in defaults, which PHP
//! reports, are not read.
//!
//! With the `var-dumper` feature, [`install_var_dumper_caster`] gives
//! symfony-var-dumper's `CurlCaster` this `curl_getinfo()`.
//!
//! Upstream: none

use std::sync::{LazyLock, Mutex, PoisonError};

use curl::easy::Easy;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use crate::response::curl_response::{HandlerState, curl_getinfo};

static CURL_HANDLE: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut info = ClassInfo::new("CurlHandle");
    info.internal = true;
    info
});

/// `CurlHandle`.
pub struct CurlHandleObject {
    easy: Mutex<Easy>,
    url: Vec<u8>,
}

impl std::fmt::Debug for CurlHandleObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CurlHandleObject")
            .field("url", &String::from_utf8_lossy(&self.url))
            .finish_non_exhaustive()
    }
}

impl CurlHandleObject {
    /// `curl_init($url)`.
    ///
    /// # Errors
    ///
    /// curl's error for a URL it refuses (PHP: `false`).
    pub fn curl_init(url: Option<&str>) -> Result<Self, curl::Error> {
        let mut easy = Easy::new();
        if let Some(url) = url {
            easy.url(url)?;
        }
        Ok(Self {
            easy: Mutex::new(easy),
            url: url.unwrap_or_default().as_bytes().to_vec(),
        })
    }

    /// `curl_getinfo($handle)`.
    pub fn curl_getinfo(&self) -> PhpArray {
        let state = HandlerState {
            wait_for: *b"H0",
            debug: Vec::new(),
            curl_info: PhpArray::new(),
            url: self.url.clone(),
            method: "GET".to_owned(),
            redirect_count: 0,
            prior: [0.0; 6],
            redirect: None,
            paused: false,
            closed: false,
            http_version: 0,
            upload_length: -1.0,
            cainfo: None,
            capath: None,
        };
        let easy = self.easy.lock().unwrap_or_else(PoisonError::into_inner);
        curl_getinfo(&*easy, &state)
    }
}

impl PhpObject for CurlHandleObject {
    fn class(&self) -> &'static str {
        "CurlHandle"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CURL_HANDLE)
    }
}

/// Gives symfony-var-dumper's `CurlCaster` this crate's `curl_getinfo()`.
#[cfg(feature = "var-dumper")]
pub fn install_var_dumper_caster() {
    symfony_var_dumper::caster::curl_caster::set_curl_getinfo(Some(std::sync::Arc::new(
        |handle: &php2rs_compatibility_tools::value::Object| {
            handle
                .downcast_ref::<CurlHandleObject>()
                .map(CurlHandleObject::curl_getinfo)
        },
    )));
}
