<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# PHP's call stack

Private workspace crate (`php2rs-call-stack`): recursion as deep as
the data, for the ports. It ports no PHP file. symfony/serializer and
symfony/validator use it. MIT. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

PHP keeps the frames of its functions on the heap, so a PHP function calls
itself as deep as `memory_limit` permits. The frames of a port are on the
thread's stack, which has a fixed size (2 MiB for a thread that Rust
starts). A full stack stops the whole process, not only the request. A
port calls `with_room()` where a recursion starts again for the next level
of its data: the call continues on a new part of stack from the heap when
the thread's stack is nearly full.

```rust
use php2rs_call_stack::with_room;

fn depth(levels: u32) -> u32 {
    with_room(|| {
        if levels == 0 {
            0
        } else {
            1 + depth(levels - 1)
        }
    })
}

assert_eq!(100_000, depth(100_000));
```

| Contract | Source | Evidence |
|---|---|---|
| `with_room()`: the call has at least 512 KiB of free stack, on the thread's stack or on a new part of 8 MiB from the heap; the thread stays the same; the part is given back when the call returns; a panic comes back to the caller | PHP's call stack (no PHP file); [stacker](https://docs.rs/stacker) 0.1.25 | `tests/with_room_test.rs`: 511 levels of 52 KiB on a 2 MiB stack, 100 times; 100,000 levels; a panic 511 levels deep. symfony/serializer's `tests/depth_test.rs` and symfony/validator's `tests/validator/depth_test.rs` (results recorded from PHP) |

There is no limit to the depth, as in PHP, where `memory_limit` ends a
request that goes too deep. A port has no `memory_limit`: each level
costs its stack frames (8 KiB for the Serializer in a release build)
until the call returns.
