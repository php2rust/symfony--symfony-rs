//! Upstream: symfony/tui Tests/Render/ConcatenatedLineBufferTest.php

use symfony_tui::Exception;
use symfony_tui::render::{ArrayLineBuffer, ConcatenatedLineBuffer, LineBufferInterface};

fn buffer() -> ConcatenatedLineBuffer {
    ConcatenatedLineBuffer::new([ArrayLineBuffer::shared(vec![b"A".to_vec()])])
}

#[test]
fn testGetLineThrowsOnOutOfBoundsIndex() {
    assert!(matches!(
        buffer().get_line(1),
        Err(Exception::OutOfBounds(_))
    ));
}

#[test]
fn testSliceThrowsOnNegativeLength() {
    assert!(matches!(
        buffer().slice(0, -1),
        Err(Exception::OutOfBounds(_))
    ));
}
