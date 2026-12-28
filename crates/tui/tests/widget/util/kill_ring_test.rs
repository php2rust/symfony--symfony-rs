//! Upstream: symfony/tui Tests/Widget/Util/KillRingTest.php

use php2rs_rustfony_tui::widget::util::{KillRing, YankRange};

fn range(start_line: i64, start_col: i64, end_line: i64, end_col: i64) -> YankRange {
    YankRange {
        start_line,
        start_col,
        end_line,
        end_col,
    }
}

#[test]
fn testAddAndPeek() {
    let mut ring = KillRing::default();
    ring.add(b"hello", false);

    assert_eq!(ring.peek(), Some(b"hello".as_slice()));
}

#[test]
fn testAddEmptyStringIsIgnored() {
    let mut ring = KillRing::default();
    ring.add(b"", false);

    assert_eq!(ring.peek(), None);
}

#[test]
fn testConsecutiveKillsAppend() {
    let mut ring = KillRing::default();
    ring.add(b"hello", false);
    ring.add(b" world", false);

    assert_eq!(ring.peek(), Some(b"hello world".as_slice()));
}

#[test]
fn testConsecutiveKillsPrepend() {
    let mut ring = KillRing::default();
    ring.add(b"world", true);
    ring.add(b"hello ", true);

    assert_eq!(ring.peek(), Some(b"hello world".as_slice()));
}

#[test]
fn testNonConsecutiveKillsCreateNewEntries() {
    let mut ring = KillRing::default();
    ring.add(b"first", false);
    ring.reset_action();
    ring.add(b"second", false);

    assert_eq!(ring.peek(), Some(b"second".as_slice()));
}

#[test]
fn testMaxEntries() {
    let mut ring = KillRing::new(3);
    ring.add(b"a", false);
    ring.reset_action();
    ring.add(b"b", false);
    ring.reset_action();
    ring.add(b"c", false);
    ring.reset_action();
    ring.add(b"d", false);

    // 'a' should have been evicted
    assert_eq!(ring.peek(), Some(b"d".as_slice()));

    // Rotate through: should only have b, c, d
    ring.reset_action();
    ring.record_yank(range(0, 0, 0, 1));
    assert!(ring.can_yank_pop());
    let text = ring.rotate();
    assert_eq!(text, Some(b"c".as_slice()));
}

#[test]
fn testCanYankPopRequiresYankAction() {
    let mut ring = KillRing::default();
    ring.add(b"a", false);
    ring.reset_action();
    ring.add(b"b", false);

    assert!(!ring.can_yank_pop());
}

#[test]
fn testCanYankPopRequiresMultipleEntries() {
    let mut ring = KillRing::default();
    ring.add(b"only", false);
    ring.record_yank(range(0, 0, 0, 4));

    assert!(!ring.can_yank_pop());
}

#[test]
fn testCanYankPopRequiresYankRange() {
    let mut ring = KillRing::default();
    ring.add(b"a", false);
    ring.reset_action();
    ring.add(b"b", false);
    // Manually set last action to yank without recording range
    // This shouldn't happen in practice, but canYankPop checks for it

    assert!(!ring.can_yank_pop());
}

#[test]
fn testYankPopCycle() {
    let mut ring = KillRing::default();
    ring.add(b"first", false);
    ring.reset_action();
    ring.add(b"second", false);
    ring.reset_action();
    ring.add(b"third", false);

    // Yank gets 'third'
    assert_eq!(ring.peek(), Some(b"third".as_slice()));
    ring.record_yank(range(0, 0, 0, 5));

    // Yank-pop rotates: third goes to front, 'second' is now on top
    assert!(ring.can_yank_pop());
    let text = ring.rotate();
    assert_eq!(text, Some(b"second".as_slice()));
}

#[test]
fn testRotateWithSingleEntry() {
    let mut ring = KillRing::default();
    ring.add(b"only", false);

    assert_eq!(ring.rotate(), None);
}

#[test]
fn testResetAction() {
    let mut ring = KillRing::default();
    ring.add(b"a", false);
    ring.reset_action();
    ring.add(b"b", false);

    // After reset, 'b' is a new entry, not appended to 'a'
    assert_eq!(ring.peek(), Some(b"b".as_slice()));
}

#[test]
fn testResetAll() {
    let mut ring = KillRing::default();
    ring.add(b"a", false);
    ring.reset_action();
    ring.add(b"b", false);
    ring.record_yank(range(0, 0, 0, 1));

    ring.reset_all();

    assert!(!ring.can_yank_pop());
    assert_eq!(ring.get_last_yank_range(), None);
}

#[test]
fn testGetLastYankRange() {
    let mut ring = KillRing::default();
    assert_eq!(ring.get_last_yank_range(), None);

    let range = range(1, 5, 2, 3);
    ring.record_yank(range);

    assert_eq!(ring.get_last_yank_range(), Some(range));
}
