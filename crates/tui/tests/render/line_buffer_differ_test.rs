//! Upstream: symfony/tui Tests/Render/LineBufferDifferTest.php

use php2rs_rustfony_tui::render::{
    ArrayLineBuffer, ChangedRange, LineBufferDiffer, SharedLineBuffer,
};
use rstest::rstest;

use super::counting_line_buffer::{CountingLineBuffer, after_transcript};

#[test]
fn testSharedTranscriptIsNotReadWhenFooterChanges() {
    let transcript = CountingLineBuffer::new(100_000);
    let previous = after_transcript(&transcript, &["footer 1"]);
    let current = after_transcript(&transcript, &["footer 2"]);

    assert_eq!(
        Some(ChangedRange {
            first: 100_000,
            last: 100_000
        }),
        LineBufferDiffer.find_changed_range(&current, &previous)
    );
    assert_eq!(0, transcript.get_read_count());
}

fn buffer(lines: &[&str]) -> SharedLineBuffer {
    ArrayLineBuffer::shared(lines.iter().map(|line| line.as_bytes().to_vec()).collect())
}

#[rstest]
#[case::identical_content(&["A", "B"], &["A", "B"], None)]
#[case::middle_lines(&["A", "X", "C", "Y", "E"], &["A", "B", "C", "D", "E"], Some(ChangedRange { first: 1, last: 3 }))]
#[case::appended_lines(&["A", "B", "C", "D"], &["A", "B"], Some(ChangedRange { first: 2, last: 3 }))]
#[case::removed_middle_line(&["A", "C", "D"], &["A", "B", "C", "D"], Some(ChangedRange { first: 1, last: 3 }))]
fn testFindChangedRange(
    #[case] current: &[&str],
    #[case] previous: &[&str],
    #[case] expected: Option<ChangedRange>,
) {
    assert_eq!(
        expected,
        LineBufferDiffer.find_changed_range(&buffer(current), &buffer(previous))
    );
}
