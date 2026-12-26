//! Port of Symfony\Component\VarDumper\Caster\FrameStub.php: one frame of
//! a backtrace, dumped with an excerpt of its source by
//! `ExceptionCaster::castFrameStub()`.
//!
//! Upstream: symfony/var-dumper Caster/FrameStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new FrameStub($frame, $keepArgs, $inTraceStub)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "FrameStub's constructor parameters"
)]
pub fn new(frame: PhpArray, keep_args: bool, in_trace_stub: bool) -> Arc<StubObject> {
    with_src_context(frame, keep_args, in_trace_stub, None)
}

/// `new FrameStub($frame, $keepArgs, $inTraceStub, $srcContext)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "FrameStub's constructor parameters"
)]
pub fn with_src_context(
    frame: PhpArray,
    keep_args: bool,
    in_trace_stub: bool,
    src_context: Option<i64>,
) -> Arc<StubObject> {
    StubObject::new(
        Kind::FrameStub {
            keep_args,
            in_trace_stub,
            src_context,
        },
        Stub {
            value: Value::Array(frame),
            ..Stub::default()
        },
    )
}
