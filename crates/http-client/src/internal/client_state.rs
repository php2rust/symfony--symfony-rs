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
    /// `$streamingResponses` of the native and curl client states: the
    /// responses the running loop reads.
    pub streaming_responses: HashSet<i64>,
}

/// `MAX_PENDING_SIZE` of `NativeResponse` and `CurlResponse`: how many
/// body bytes a response that is streamed may have waiting.
const MAX_PENDING_SIZE: usize = 1_048_576;

impl ClientState {
    /// `$pendingSize >= self::MAX_PENDING_SIZE &&
    /// isset($multi->streamingResponses[$id])`. PHP counts the bytes it
    /// adds to the activity list and those the loop takes from it; here
    /// the list itself is measured.
    pub fn is_full(&self, id: i64) -> bool {
        self.streaming_responses.contains(&id)
            && MAX_PENDING_SIZE
                <= self.handles_activity.get(&id).map_or(0, |activity| {
                    activity
                        .iter()
                        .map(|item| match item {
                            Activity::Data(data) => data.len(),
                            _ => 0,
                        })
                        .sum()
                })
    }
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

    /// `$multi->streamingResponses = array_fill_keys(array_keys($responses),
    /// true)`.
    pub fn set_streaming<R>(&self, responses: &[(i64, R)]) {
        let mut state = self.lock();
        if state.streaming_responses.len() != responses.len()
            || responses
                .iter()
                .any(|(id, _)| !state.streaming_responses.contains(id))
        {
            state.streaming_responses = responses.iter().map(|(id, _)| *id).collect();
        }
    }

    /// The same state.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
