//! Upstream: symfony/tui Tests/Render/ArrayLineBufferTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::render::{ArrayLineBuffer, LineBufferInterface};

#[test]
fn testGetLineThrowsOnOutOfBoundsIndex() {
    assert!(matches!(
        ArrayLineBuffer::new(vec![b"A".to_vec()]).get_line(1),
        Err(Exception::OutOfBounds(_))
    ));
}

#[test]
fn testSliceThrowsOnNegativeOffset() {
    assert!(matches!(
        ArrayLineBuffer::new(vec![b"A".to_vec()]).slice(-1, 1),
        Err(Exception::OutOfBounds(_))
    ));
}
