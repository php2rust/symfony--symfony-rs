//! Port of Symfony\Component\VarDumper\Caster\PreviousExceptionStub.php: a
//! previous exception, dumped without the trace frames that its wrapper
//! also has. The cloner casts the exception separately, so that a direct
//! reference to the same exception keeps the full trace.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/PreviousExceptionStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new PreviousExceptionStub($exception, $sharedFrames)`.
pub(crate) fn new(exception: Value, shared_frames: i64) -> Arc<StubObject> {
    StubObject::new(
        Kind::PreviousExceptionStub(shared_frames),
        Stub {
            value: exception,
            ..Stub::default()
        },
    )
}
