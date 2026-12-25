//! `with_room()`: a recursion that needs many times the thread's stack
//! ends, on the same thread, and the stack is given back.
//!
//! Upstream: none

use std::hint::black_box;
use std::thread::{self, ThreadId};

use symfony_php_call_stack::with_room;

/// The stack of a thread that Rust starts with no size given.
const THREAD_STACK: usize = 2 * 1024 * 1024;

/// What one level keeps on the stack: as much as one level of the
/// Serializer in a debug build.
const FRAME: usize = 52 * 1024;

/// The levels of `json_decode()`'s deepest document.
const LEVELS: usize = 511;

/// Goes `levels` deep with [`FRAME`] bytes on the stack for each level,
/// and gives the number of levels and the thread of the deepest one.
fn descend(levels: usize) -> (usize, ThreadId) {
    with_room(|| {
        #[expect(
            clippy::large_stack_arrays,
            reason = "the test needs a large frame on the stack"
        )]
        let frame = black_box([1_u8; FRAME]);
        if levels == 0 {
            return (0, thread::current().id());
        }
        let (below, thread) = descend(levels - 1);
        (below + usize::from(frame[levels % FRAME]), thread)
    })
}

fn on_small_stack<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> T {
    thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_recursion_deeper_than_the_stack_ends_on_the_same_thread() {
    // 511 levels of 52 KiB are 26 MiB, on a stack of 2 MiB
    let (levels, same_thread) = on_small_stack(|| {
        let (levels, thread) = descend(LEVELS);
        (levels, thread == thread::current().id())
    });
    assert_eq!((levels, same_thread), (LEVELS, true));
}

#[test]
fn the_stack_is_given_back_after_each_recursion() {
    // Each of the 100 recursions needs 26 MiB: they do not add up
    let total = on_small_stack(|| (0..100).map(|_| descend(LEVELS).0).sum::<usize>());
    assert_eq!(total, 100 * LEVELS);
}

#[test]
fn the_depth_has_no_limit() {
    // The README's example
    fn depth(levels: u32) -> u32 {
        with_room(|| {
            if levels == 0 {
                0
            } else {
                1 + depth(levels - 1)
            }
        })
    }
    assert_eq!(on_small_stack(|| depth(100_000)), 100_000);
}

#[test]
fn a_panic_comes_back_through_the_new_stack() {
    fn fail_at_the_bottom(levels: usize) -> usize {
        with_room(|| {
            #[expect(
                clippy::large_stack_arrays,
                reason = "the test needs a large frame on the stack"
            )]
            let frame = black_box([1_u8; FRAME]);
            assert!(levels > 0, "the bottom");
            fail_at_the_bottom(levels - 1) + usize::from(frame[0])
        })
    }
    let panic = thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(|| fail_at_the_bottom(LEVELS))
        .unwrap()
        .join()
        .unwrap_err();
    assert_eq!(panic.downcast_ref::<&str>().copied(), Some("the bottom"));
}
