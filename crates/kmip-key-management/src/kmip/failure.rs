//! Port of OperationFailed.php and FrameTooLarge.php of
//! Symfony\Component\KeyManagement\Bridge\Kmip\Kmip.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/OperationFailed.php Kmip/FrameTooLarge.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_key_management::exception::{FRAME_TOO_LARGE, OPERATION_FAILED};

/// The result "Operation Failed" of a KMIP server.
///
/// The message names the reason code only: the text that the server sent is
/// not in it. `has_operation` tells whether the answer named the operation
/// that failed; without it, a failure is never taken for a missing key or
/// a bad ciphertext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationFailed {
    pub reason: i64,
    pub has_operation: bool,
}

impl OperationFailed {
    /// `OperationFailed::class`.
    pub const CLASS: &'static str = OPERATION_FAILED;

    /// `new OperationFailed($reason, $hasOperation)`.
    pub const fn new(reason: i64, has_operation: bool) -> Self {
        Self {
            reason,
            has_operation,
        }
    }

    /// The exception, whose properties are the reason and the flag.
    pub fn into_thrown(self) -> Thrown {
        let message = format!("KMIP operation failed (reason 0x{:X}).", self.reason);
        Thrown::new(Self::CLASS, message, 0)
            .with_property("reason", Value::Int(self.reason))
            .with_property("hasOperation", Value::Bool(self.has_operation))
    }

    /// The failure that `e` is about, when it is one (`catch
    /// (OperationFailed $e)`).
    pub fn of(e: &Thrown) -> Option<Self> {
        if e.class != Self::CLASS {
            return None;
        }
        match (e.property("reason"), e.property("hasOperation")) {
            (Some(Value::Int(reason)), Some(Value::Bool(has_operation))) => {
                Some(Self::new(*reason, *has_operation))
            }
            _ => None,
        }
    }
}

/// `new FrameTooLarge($message)`: an item does not fit in one frame. A
/// decryption takes it for a bad ciphertext, because the size comes from
/// the stored one.
pub fn frame_too_large(message: &str) -> Thrown {
    Thrown::new(FRAME_TOO_LARGE, message, 0)
}
