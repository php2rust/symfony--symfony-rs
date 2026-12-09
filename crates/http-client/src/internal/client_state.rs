//! Port of Symfony\Component\HttpClient\Internal\ClientState.php: what the
//! event loop shares between the responses of one client.
//!
//! Upstream: symfony/http-client Internal/ClientState.php

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::contracts::Chunk;
use crate::exception::Exception;

/// One entry of a response's activity list.
#[derive(Debug)]
pub enum Activity {
    /// Body bytes.
    Data(Vec<u8>),
    /// A chunk to yield as it is (first, informational or error chunk).
    Chunk(Chunk),
    /// The end of the response: PHP's `null` followed by the error, or by
    /// `null` when it completed.
    End(Option<Exception>),
}

/// `ClientState`.
#[derive(Debug, Default)]
pub struct ClientState {
    /// `$handlesActivity`, by response id.
    pub handles_activity: HashMap<i64, VecDeque<Activity>>,
    /// `$openHandles`: responses still waiting for the network.
    pub open_handles: HashSet<i64>,
    /// `$lastTimeout`.
    pub last_timeout: Option<f64>,
}

/// A client state shared by a client and its responses.
#[derive(Debug, Clone, Default)]
pub struct Multi(Arc<Mutex<ClientState>>);

impl Multi {
    pub fn new() -> Self {
        Self::default()
    }

    /// The state, locked: hold it only for a short update, never while
    /// calling code that may run the event loop again.
    pub fn lock(&self) -> MutexGuard<'_, ClientState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$multi->handlesActivity[$id][] = $activity`.
    pub fn push(&self, id: i64, activity: Activity) {
        self.lock()
            .handles_activity
            .entry(id)
            .or_default()
            .push_back(activity);
    }

    /// The same state.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
