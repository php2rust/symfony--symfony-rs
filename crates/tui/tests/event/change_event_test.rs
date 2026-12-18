//! Upstream: symfony/tui Tests/Event/ChangeEventTest.php

use rstest::rstest;
use symfony_tui::event::ChangeEvent;
use symfony_tui::widget::TextWidget;

#[rstest]
#[case::empty_string(b"", true)]
#[case::whitespace_only(b"   ", true)]
#[case::tabs_and_spaces(b"\t \n", true)]
#[case::non_empty_value(b"hello", false)]
#[case::value_with_surrounding_whitespace(b"  hello  ", false)]
fn testIsBlank(#[case] value: &[u8], #[case] expected: bool) {
    // A TextWidget stands for upstream's stub of the abstract widget.
    let event = ChangeEvent::new(TextWidget::new(""), value);

    assert_eq!(expected, event.is_blank());
}
