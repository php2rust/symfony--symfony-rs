//! Port of Symfony\Component\VarDumper\Caster\TraceStub.php: a backtrace,
//! dumped frame by frame by `ExceptionCaster::castTraceStub()`.
//!
//! Upstream: symfony/var-dumper Caster/TraceStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::cloner::stub::{Kind, Stub, StubObject, TraceOptions};

/// `new TraceStub($trace, $keepArgs, $sliceOffset, $sliceLength,
/// $numberingOffset, $srcContext)`.
pub fn new(trace: PhpArray, options: TraceOptions) -> Arc<StubObject> {
    StubObject::new(
        Kind::TraceStub(options),
        Stub {
            value: Value::Array(trace),
            ..Stub::default()
        },
    )
}
