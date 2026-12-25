//! PHP's call stack for the ports whose recursion is as deep as their
//! data.
//!
//! PHP keeps the frames of its functions on the heap, so a PHP function
//! calls itself as deep as `memory_limit` permits: the Serializer follows
//! the 511 nested objects that `json_decode()` reads, and the Validator
//! validates them. The frames of a port are on the thread's stack, which
//! has a fixed size (2 MiB for a thread that Rust starts), and a full
//! stack stops the whole process, not only the request.
//!
//! A port calls [`with_room`] where such a recursion starts again for the
//! next level of the data. The call continues on a new part of stack from
//! the heap when the thread's stack is nearly full, and gives the part
//! back when it returns. The thread stays the same, so the request's
//! thread-local state stays visible.
//!
//! Upstream: none

/// The stack that must be free when a level starts. The largest level
/// measured is 52 KiB (the Serializer with an `ObjectNormalizer`, debug
/// build, December 25); the rest is for the code that the level calls.
const RED_ZONE: usize = 512 * 1024;

/// The size of each new part of the stack: about 150 levels of the
/// Serializer in a debug build, and 1,000 in a release build.
const SEGMENT: usize = 8 * 1024 * 1024;

/// Runs `call` with at least 512 KiB of free stack: on the thread's stack
/// when it has that much free, and else on a new part of 8 MiB from the
/// heap.
pub fn with_room<T>(call: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(RED_ZONE, SEGMENT, call)
}
