//! Port of Symfony\Component\HttpClient\Internal\CurlClientState.php and
//! Internal\DnsCache.php: the state `CurlHttpClient` shares with its
//! responses.
//!
//! PHP's class extends `ClientState`; here it holds one ([`Multi`]), which
//! the event loop uses, next to the curl client's own fields.
//!
//! The curl multi handle and its easy handles may only be used from the
//! thread that made them, so a worker thread owns them: the multi handle
//! is made the first time it is needed (PHP's lazy `$handle`), and the
//! client and its responses send it jobs ([`CurlClientState::run`]). A job
//! cannot run while a curl callback runs on the worker thread (curl calls
//! the user's callbacks there), so what such a callback asks for (closing
//! a response, pausing it, a new request) waits in [`Pending`] until the
//! worker can do it, as PHP defers the work of a canary while
//! `$performing` is set.
//!
//! Not ported: HTTP/2 server push (`$pushedResponses`, `handlePush()`) and
//! the share handles. Easy handles of one multi handle already share the
//! DNS cache and the connection cache; `$share` and `$persistentShare` are
//! kept as identities that `reset()` renews, as PHP's lazy handles are.
//!
//! Upstream: symfony/http-client Internal/CurlClientState.php Internal/DnsCache.php

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use curl::easy::Easy2;
use curl::multi::{Easy2Handle, Multi as CurlMulti};
use php2rs_compatibility_tools::value::PhpArray;
use psr_log::LoggerInterface;

use crate::exception::Exception;
use crate::internal::client_state::{Activity, Multi};
use crate::response::curl_response::{self, CurlHandler};
use crate::response::transport::now;

/// `CURL_VERSION_HTTP2`.
pub const CURL_VERSION_HTTP2: i64 = 1 << 16;
/// `CURL_VERSION_HTTPS_PROXY`.
pub const CURL_VERSION_HTTPS_PROXY: i64 = 1 << 21;
/// `CURL_VERSION_HTTP3`.
pub const CURL_VERSION_HTTP3: i64 = 1 << 25;

/// The part of `curl_version()` the client reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurlVersion {
    /// `version_number`.
    pub version_number: u32,
    /// `features`: `CURL_VERSION_*` bits.
    pub features: i64,
}

impl CurlVersion {
    /// `curl_version()` of the libcurl the crate links.
    fn get() -> Self {
        let version = curl::Version::get();
        let mut features = 0;
        for (on, bit) in [
            (version.feature_ipv6(), 1 << 0),
            (version.feature_ssl(), 1 << 2),
            (version.feature_libz(), 1 << 3),
            (version.feature_ntlm(), 1 << 4),
            (version.feature_async_dns(), 1 << 7),
            (version.feature_largefile(), 1 << 9),
            (version.feature_idn(), 1 << 10),
            (version.feature_unix_domain_socket(), 1 << 19),
            (version.feature_http2(), CURL_VERSION_HTTP2),
            (version.feature_https_proxy(), CURL_VERSION_HTTPS_PROXY),
            (version.feature_http3(), CURL_VERSION_HTTP3),
        ] {
            if on {
                features |= bit;
            }
        }
        Self {
            version_number: version.version_num(),
            features,
        }
    }
}

fn version_cell() -> &'static Mutex<Option<CurlVersion>> {
    static VERSION: Mutex<Option<CurlVersion>> = Mutex::new(None);
    &VERSION
}

/// `CurlClientState::$curlVersion`, read the first time it is needed.
pub fn curl_version() -> CurlVersion {
    *version_cell()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(CurlVersion::get)
}

/// `CurlClientState::$curlVersion = $version`: the tests make the client
/// believe libcurl has other features.
pub fn set_curl_version(version: CurlVersion) {
    *version_cell()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(version);
}

/// `DnsCache`.
#[derive(Debug, Default, Clone)]
pub struct DnsCache {
    /// `$hostnames`: resolved IPs by host name (`null` to forget one).
    pub hostnames: PhpArray,
    /// `$removals`: the `CURLOPT_RESOLVE` entries that undo `$hostnames`.
    pub removals: Vec<String>,
    /// `$evictions`: the removals to send with the next request.
    pub evictions: Vec<String>,
}

impl DnsCache {
    /// Forgets the resolved hosts, and what undoes them in libcurl's cache
    /// goes with the next request.
    pub fn evict(&mut self) {
        if self.evictions.is_empty() {
            self.evictions = std::mem::take(&mut self.removals);
        } else {
            self.removals.clear();
        }
        self.hostnames = PhpArray::new();
    }
}

/// What a curl callback asked for while the worker was busy.
pub enum Pending {
    /// A new request: its easy handle waits to be added.
    Attach(i64, Box<Easy2<CurlHandler>>),
    /// A closed response: its easy handle is removed and dropped.
    Remove(i64),
    /// A paused response: its easy handle leaves the multi handle.
    Detach(i64),
    /// A resumed response: its easy handle goes back to the multi handle.
    Resume(i64),
}

impl fmt::Debug for Pending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Attach(id, _) => write!(f, "Attach({id})"),
            Self::Remove(id) => write!(f, "Remove({id})"),
            Self::Detach(id) => write!(f, "Detach({id})"),
            Self::Resume(id) => write!(f, "Resume({id})"),
        }
    }
}

/// The fields of `CurlClientState`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $performing, and whether $handlesToRemove holds some"
)]
#[derive(Default)]
pub struct Fields {
    /// `$performing`.
    pub performing: bool,
    /// `$dnsCache`.
    pub dns_cache: DnsCache,
    /// `$pauseExpiries`: when each paused response resumes, in order.
    pub pause_expiries: Vec<(i64, f64)>,
    /// `$pausedHandles`: the responses that wait for the loop to take what
    /// they received.
    pub paused_handles: HashSet<i64>,
    /// `$execCounter`.
    pub exec_counter: i64,
    /// `$logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// `$ntlmRequiresFreshConnection`: origin keys, in the order they were
    /// found.
    pub ntlm_requires_fresh_connection: Vec<String>,
    /// The identity of `$share`, once made.
    share: Option<u64>,
    /// The identity of `$persistentShare`, once made.
    persistent_share: Option<u64>,
    /// The work curl callbacks asked for, and the handles to remove
    /// (`$handlesToRemove`).
    pub pending: Vec<Pending>,
    /// Whether a response was closed since the last `removeHandles()`.
    pub has_closed: bool,
}

impl fmt::Debug for Fields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fields")
            .field("performing", &self.performing)
            .field("dns_cache", &self.dns_cache)
            .field("pause_expiries", &self.pause_expiries)
            .field("paused_handles", &self.paused_handles)
            .field("exec_counter", &self.exec_counter)
            .field(
                "ntlm_requires_fresh_connection",
                &self.ntlm_requires_fresh_connection,
            )
            .field("pending", &self.pending)
            .finish_non_exhaustive()
    }
}

/// What the client, its responses and the worker thread share.
#[derive(Debug)]
pub struct Shared {
    /// The `ClientState` part.
    pub multi: Multi,
    fields: Mutex<Fields>,
}

impl Shared {
    /// The fields, locked: hold them only for a short update.
    pub fn lock(&self) -> MutexGuard<'_, Fields> {
        self.fields.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A job for the worker thread.
type Job = Box<dyn FnOnce(&mut CurlWorker) + Send>;

/// The worker thread: where its jobs go.
#[derive(Debug)]
struct Worker {
    jobs: mpsc::Sender<Job>,
    thread: ThreadId,
}

/// `CurlClientState`.
pub struct CurlClientState {
    shared: Arc<Shared>,
    /// `$handle`: the worker thread that owns the multi handle.
    worker: Mutex<Option<Worker>>,
    max_host_connections: i64,
    max_pending_pushes: i64,
}

impl fmt::Debug for CurlClientState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CurlClientState")
            .field("shared", &self.shared)
            .field("max_host_connections", &self.max_host_connections)
            .field("max_pending_pushes", &self.max_pending_pushes)
            .finish_non_exhaustive()
    }
}

/// A new share handle's identity.
fn next_share() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl CurlClientState {
    /// `new CurlClientState($maxHostConnections, $maxPendingPushes)`.
    pub fn new(max_host_connections: i64, max_pending_pushes: i64) -> Self {
        // self::$curlVersion ??= curl_version()
        curl_version();
        Self {
            shared: Arc::new(Shared {
                multi: Multi::new(),
                fields: Mutex::new(Fields {
                    exec_counter: i64::MIN,
                    ..Fields::default()
                }),
            }),
            worker: Mutex::new(None),
            max_host_connections,
            max_pending_pushes,
        }
    }

    /// `CurlClientState::originKey($scheme, $host, $port)`.
    pub fn origin_key(scheme: &str, host: &str, port: Option<i64>) -> String {
        let scheme = scheme.trim_end_matches(':').to_ascii_lowercase();
        let port = port.unwrap_or(if "https" == scheme { 443 } else { 80 });
        format!("{scheme}://{}:{port}", host.to_ascii_lowercase())
    }

    /// What the worker thread shares.
    pub const fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// The `ClientState` part.
    pub fn multi(&self) -> &Multi {
        &self.shared.multi
    }

    /// The fields, locked: hold them only for a short update.
    pub fn lock(&self) -> MutexGuard<'_, Fields> {
        self.shared.lock()
    }

    /// `isset($this->handle)`.
    pub fn has_handle(&self) -> bool {
        self.worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// `isset($this->share)`.
    pub fn has_share(&self) -> bool {
        self.lock().share.is_some()
    }

    /// `isset($this->persistentShare)`.
    pub fn has_persistent_share(&self) -> bool {
        self.lock().persistent_share.is_some()
    }

    /// `$this->share`, made when needed.
    pub fn share(&self) -> u64 {
        *self.lock().share.get_or_insert_with(next_share)
    }

    /// `$this->persistentShare`: PHP before 8.5 uses `$this->share`.
    pub fn persistent_share(&self) -> u64 {
        let share = self.share();
        self.lock().persistent_share = Some(share);
        share
    }

    /// `CurlResponse::removeHandles($multi)`: removes the handles of
    /// closed responses from the multi handle. Closing a response while
    /// performing defers this until performing ends.
    pub fn remove_handles(&self) {
        if self.is_worker_thread() || !std::mem::take(&mut self.lock().has_closed) {
            return;
        }

        self.run(CurlWorker::apply_pending);

        if self.multi().lock().open_handles.is_empty() {
            // Schedule DNS cache eviction for the next request
            self.lock().dns_cache.evict();
        }
    }

    /// `reset($shutdown)`.
    pub fn reset(&self, shutdown: bool) {
        {
            let mut fields = self.lock();
            fields.dns_cache.evict();
            fields.ntlm_requires_fresh_connection.clear();
            fields.share = None;
        }

        if shutdown && self.multi().lock().open_handles.is_empty() {
            // Drop the multi handle to close its idle connections, unless a response still needs it
            *self.worker.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
    }

    /// Does what a response asks for on the worker thread: later when
    /// this is the worker thread (a curl callback runs), else now.
    pub fn submit(&self, pending: Pending) {
        if self.is_worker_thread() {
            self.lock().pending.push(pending);
            return;
        }
        let shared = Arc::clone(&self.shared);
        shared.lock().pending.push(pending);
        if self.run(CurlWorker::apply_pending).is_none() {
            // No worker: what waits is dropped with the state.
        }
    }

    /// Whether this is the worker thread, where curl calls back.
    pub fn is_worker_thread(&self) -> bool {
        self.worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|w| w.thread == std::thread::current().id())
    }

    /// Runs `job` on the worker thread, which is started when needed, and
    /// gives its result; `None` on the worker thread itself (a curl
    /// callback cannot use the multi handle) or when the worker is gone.
    pub fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut CurlWorker) -> T + Send + 'static,
    ) -> Option<T> {
        let jobs = {
            let mut worker = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
            if worker.is_none() {
                *worker = Some(self.start_worker()?);
            }
            let worker = worker.as_ref()?;
            if worker.thread == std::thread::current().id() {
                return None;
            }
            worker.jobs.clone()
        };
        let (result_tx, result_rx) = mpsc::sync_channel(1);
        jobs.send(Box::new(move |worker: &mut CurlWorker| {
            let _ = result_tx.send(job(worker));
        }))
        .ok()?;
        result_rx.recv().ok()
    }

    /// The lazy `$handle` of `__get()`: a multi handle that multiplexes
    /// HTTP/2 and limits the connections per host.
    fn start_worker(&self) -> Option<Worker> {
        let (jobs, rx) = mpsc::channel::<Job>();
        let max_host_connections = self.max_host_connections;
        let shared = Arc::clone(&self.shared);
        let thread = std::thread::Builder::new()
            .name("curl-multi".to_owned())
            .spawn(move || {
                let mut multi = CurlMulti::new();
                // Don't enable HTTP/1.1 pipelining: it forces responses to be sent in order
                let _ = multi.pipelining(false, true);
                let max_connects = if 0 < max_host_connections {
                    match multi.set_max_host_connections(
                        usize::try_from(max_host_connections).unwrap_or(usize::MAX),
                    ) {
                        Ok(()) => (50 * max_host_connections).min(4_294_967_295),
                        Err(_) => max_host_connections,
                    }
                } else {
                    max_host_connections
                };
                if 0 < max_connects {
                    let _ =
                        multi.set_max_connects(usize::try_from(max_connects).unwrap_or(usize::MAX));
                }
                let mut worker = CurlWorker {
                    multi,
                    attached: HashMap::new(),
                    detached: HashMap::new(),
                    shared,
                };
                for job in rx {
                    job(&mut worker);
                }
                worker.shutdown();
            })
            .ok()?;
        Some(Worker {
            jobs,
            thread: thread.thread().id(),
        })
    }
}

impl Drop for CurlClientState {
    /// Drops the work that no worker did: its easy handles share what the
    /// state holds.
    fn drop(&mut self) {
        let pending = std::mem::take(&mut self.lock().pending);
        drop(pending);
    }
}

/// The worker thread's state: the multi handle and the easy handles,
/// attached to it or paused out of it.
pub struct CurlWorker {
    /// The multi handle.
    pub multi: CurlMulti,
    /// The easy handles in the multi handle, by response id.
    pub attached: HashMap<i64, Easy2Handle<CurlHandler>>,
    /// The easy handles out of it (paused), by response id.
    pub detached: HashMap<i64, Easy2<CurlHandler>>,
    /// What the client and its responses share.
    pub shared: Arc<Shared>,
}

impl CurlWorker {
    /// `curl_multi_add_handle()`: the response's activity gets the error
    /// when curl refuses the handle.
    pub fn attach(&mut self, id: i64, easy: Easy2<CurlHandler>) -> bool {
        match self.multi.add2(easy) {
            Ok(mut handle) => {
                let token = usize::try_from(id).unwrap_or(usize::MAX);
                let _ = handle.set_token(token);
                // curl_pause($ch, CURLPAUSE_CONT)
                let _ = handle.unpause_read();
                let _ = handle.unpause_write();
                self.attached.insert(id, handle);
                true
            }
            Err(e) => {
                self.shared
                    .multi
                    .push(id, Activity::End(Some(Exception::transport(e.to_string()))));
                false
            }
        }
    }

    /// `curl_multi_remove_handle()`: the easy handle, with its last info
    /// kept by the response.
    pub fn detach(&mut self, id: i64) -> Option<Easy2<CurlHandler>> {
        if let Some(easy) = self.detached.remove(&id) {
            return Some(easy);
        }
        let handle = self.attached.remove(&id)?;
        let easy = self.multi.remove2(handle).ok()?;
        curl_response::store_info(&easy);
        Some(easy)
    }

    /// Removes a closed response's easy handle and drops it.
    pub fn remove(&mut self, id: i64) {
        drop(self.detach(id));
        self.shared.multi.lock().handles_activity.remove(&id);
    }

    /// Does the work curl callbacks asked for.
    pub fn apply_pending(&mut self) {
        loop {
            let pending = std::mem::take(&mut self.shared.lock().pending);
            if pending.is_empty() {
                return;
            }
            for item in pending {
                match item {
                    Pending::Attach(id, easy) => {
                        self.attach(id, *easy);
                    }
                    Pending::Remove(id) => self.remove(id),
                    Pending::Detach(id) => {
                        if let Some(easy) = self.detach(id) {
                            self.detached.insert(id, easy);
                        }
                    }
                    Pending::Resume(id) => self.resume(id),
                }
            }
        }
    }

    /// What `perform()` does with `$pausedHandles`: a handle goes on once
    /// the loop took what it received, or does not read it any more
    /// (pausing unread responses can block queued requests when every
    /// connection is busy).
    pub fn resume_read(&mut self) {
        let ids: Vec<i64> = {
            let mut fields = self.shared.lock();
            if fields.paused_handles.is_empty() {
                return;
            }
            let multi = self.shared.multi.lock();
            let ids: Vec<i64> = fields
                .paused_handles
                .iter()
                .copied()
                .filter(|id| {
                    multi
                        .handles_activity
                        .get(id)
                        .is_none_or(VecDeque::is_empty)
                        || !multi.streaming_responses.contains(id)
                })
                .filter(|id| fields.pause_expiries.iter().all(|(j, _)| j != id))
                .collect();
            drop(multi);
            for id in &ids {
                fields.paused_handles.remove(id);
            }
            ids
        };
        for id in ids {
            if let Some(handle) = self.attached.get(&id) {
                // curl_pause($ch, CURLPAUSE_CONT)
                let _ = handle.unpause_write();
            }
        }
    }

    /// `curl_pause($ch, CURLPAUSE_CONT)` and `curl_multi_add_handle()`.
    pub fn resume(&mut self, id: i64) {
        if let Some(easy) = self.detached.get(&id) {
            curl_response::set_paused(easy.get_ref(), false);
        } else if let Some(handle) = self.attached.get(&id) {
            curl_response::set_paused(handle.get_ref(), false);
        }
        if let Some(easy) = self.detached.remove(&id) {
            self.attach(id, easy);
        } else if let Some(handle) = self.attached.get(&id) {
            let _ = handle.unpause_read();
            let _ = handle.unpause_write();
        }
    }

    /// `select()`'s wait: `-1` when curl fails.
    pub fn select(&mut self, timeout: f64) -> i32 {
        let mut timeout = timeout;
        let mut start = None;
        let expiries = self.shared.lock().pause_expiries.clone();
        if !expiries.is_empty() {
            let now = now();
            start = Some(now);
            for (id, pause_expiry) in expiries {
                if now < pause_expiry {
                    timeout = timeout.min(pause_expiry - now);
                    break;
                }
                self.shared.lock().pause_expiries.retain(|(j, _)| *j != id);
                self.resume(id);
            }
        }
        self.apply_pending();

        // curl_multi_select() passes the timeout to curl as milliseconds in a signed
        // 32-bit int, so it rejects anything above 2147483.647 seconds: a warning on
        // PHP < 8.5, a ValueError since. A large timeout or max_duration reaches that.
        // The lower bound is clamped by the caller, in TransportResponseTrait.
        let timeout = timeout.min(2_147_483.647);
        if !(0.0..=2_147_483.647).contains(&timeout) {
            return 0;
        }

        let selected = match self
            .multi
            .wait(&mut [], Duration::from_secs_f64(timeout.max(0.0)))
        {
            Ok(n) => i32::try_from(n).unwrap_or(i32::MAX),
            Err(_) => -1,
        };
        if 0 != selected {
            return selected;
        }

        if let Some(start) = start {
            let has_expiries = !self.shared.lock().pause_expiries.is_empty();
            let left = timeout - (now() - start);
            if has_expiries && 0.0 < left {
                std::thread::sleep(Duration::from_secs_f64(left));
            }
        }
        0
    }

    /// Drops every easy handle before the multi handle. The pending work
    /// stays: after `reset(true)` this thread can end late, and a new
    /// request may wait there for the next worker.
    fn shutdown(&mut self) {
        let ids: Vec<i64> = self.attached.keys().copied().collect();
        for id in ids {
            self.remove(id);
        }
        self.detached.clear();
    }
}
