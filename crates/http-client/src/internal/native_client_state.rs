//! Port of Symfony\Component\HttpClient\Internal\NativeClientState.php: the
//! state `NativeHttpClient` shares with its responses.
//!
//! PHP's class extends `ClientState`; here it holds one ([`Multi`]), which
//! the event loop uses, next to the native client's own fields. PHP's
//! `$openHandles` entries keep references to the response's fields; here
//! they are the responses themselves, held weakly as PHP's canary does not
//! keep a response alive.
//!
//! Upstream: symfony/http-client Internal/NativeClientState.php

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError, Weak};

use crate::internal::client_state::Multi;
use crate::response::native_response::NativeResponse;

/// `NativeClientState`.
#[derive(Debug)]
pub struct NativeClientState {
    /// The `ClientState` part.
    pub multi: Multi,
    /// `$id`.
    pub id: i64,
    fields: Mutex<Fields>,
}

/// The fields of `NativeClientState`.
#[derive(Debug)]
pub struct Fields {
    /// `$maxHostConnections`.
    pub max_host_connections: i64,
    /// `$responseCount`.
    pub response_count: i64,
    /// `$dnsCache`: IPs by host name.
    pub dns_cache: HashMap<String, String>,
    /// `$sleep`.
    pub sleep: bool,
    /// `$hosts`: open connections by host.
    pub hosts: HashMap<String, i64>,
    /// The entries of `$openHandles` with a stream, in PHP's order.
    pub open_handles: Vec<(i64, Weak<NativeResponse>)>,
}

impl Default for NativeClientState {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeClientState {
    /// `new NativeClientState()`: the id is `random_int(PHP_INT_MIN,
    /// PHP_INT_MAX)`.
    pub fn new() -> Self {
        let id = getrandom::u64().map_or_else(
            |_| {
                static NEXT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            |n| i64::from_ne_bytes(n.to_ne_bytes()),
        );
        Self {
            multi: Multi::new(),
            id,
            fields: Mutex::new(Fields {
                max_host_connections: i64::MAX,
                response_count: 0,
                dns_cache: HashMap::new(),
                sleep: false,
                hosts: HashMap::new(),
                open_handles: Vec::new(),
            }),
        }
    }

    /// The fields, locked: hold them only for a short update.
    pub fn lock(&self) -> MutexGuard<'_, Fields> {
        self.fields.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `reset()`.
    pub fn reset(&self) {
        let mut fields = self.lock();
        fields.response_count = 0;
        fields.dns_cache.clear();
        fields.hosts.clear();
    }
}
