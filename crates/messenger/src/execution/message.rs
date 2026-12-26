//! Port of the messages of Symfony\Component\Messenger\Execution\Message
//! that a parallel worker and its parent send each other.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/Message/DeferredEnvelopeMessage.php Execution/Message/DispatchEnvelopeMessage.php Execution/Message/FlushBatchHandlersMessage.php Execution/Message/HandledEnvelopeMessage.php

use super::Force;
use crate::Envelope;
use crate::exception::Throwable;

/// `DeferredEnvelopeMessage`: a batch handler keeps the message for later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeferredEnvelopeMessage {
    pub request_id: u64,
}

/// `DispatchEnvelopeMessage`.
#[derive(Debug, Clone)]
pub struct DispatchEnvelopeMessage {
    pub request_id: u64,
    pub envelope: Envelope,
    pub trusted: bool,
}

/// `FlushBatchHandlersMessage`: sent back once the flush is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlushBatchHandlersMessage {
    pub force: Force,
}

/// `HandledEnvelopeMessage`: the outcome of a message.
#[derive(Debug, Clone)]
pub struct HandledEnvelopeMessage {
    pub request_id: u64,
    pub envelope: Envelope,
    pub error: Option<Throwable>,
}

/// What the parent sends to a worker.
#[derive(Debug, Clone)]
pub enum WorkerRequest {
    Dispatch(DispatchEnvelopeMessage),
    Flush(FlushBatchHandlersMessage),
}

/// What a worker sends to its parent.
#[derive(Debug, Clone)]
pub enum WorkerResponse {
    Deferred(DeferredEnvelopeMessage),
    Handled(HandledEnvelopeMessage),
    Flushed(FlushBatchHandlersMessage),
    /// `null`: the worker stops and reads no more message.
    Stopped,
}
