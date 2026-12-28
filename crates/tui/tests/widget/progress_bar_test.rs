//! Upstream: symfony/tui Tests/Widget/ProgressBarTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{ProgressBarWidget, Widget, WidgetRef};
use php2rs_rustfony_tui::{Tui, TuiOptions};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, contains, show};

/// `$bar->render(new RenderContext($columns, $rows))`.
fn render(bar: &ProgressBarWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    bar.render(&RenderContext::new(columns, rows)).unwrap()
}

/// `new VirtualTerminal($columns, $rows)`.
fn terminal(columns: i64, rows: i64) -> Rc<RefCell<VirtualTerminal>> {
    Rc::new(RefCell::new(VirtualTerminal::new(columns, rows, false)))
}

/// `mb_strwidth(preg_replace('/\x1b\[[^m]*m/', '', $content))`.
fn plain_width(content: &[u8]) -> usize {
    AnsiUtils::visible_width(&AnsiUtils::strip_ansi_codes(content))
}

#[test]
fn testConstructionDeterminate() {
    let bar = ProgressBarWidget::new(100);

    assert_eq!(100, bar.get_max_steps());
    assert_eq!(0, bar.get_progress());
    assert_eq!(0.0, bar.get_progress_percent());
}

#[test]
fn testConstructionIndeterminate() {
    let bar = ProgressBarWidget::new(0);

    assert_eq!(0, bar.get_max_steps());
    assert_eq!(0, bar.get_progress());
}

#[test]
fn testAdvance() {
    let bar = ProgressBarWidget::new(100);
    bar.advance(10);

    assert_eq!(10, bar.get_progress());
    assert!((0.1 - bar.get_progress_percent()).abs() <= 0.001);

    bar.advance(5);
    assert_eq!(15, bar.get_progress());
}

#[test]
fn testSetProgress() {
    let bar = ProgressBarWidget::new(100);
    bar.set_progress(50);

    assert_eq!(50, bar.get_progress());
    assert!((0.5 - bar.get_progress_percent()).abs() <= 0.001);
}

#[test]
fn testSetProgressBeyondMaxExtendsMax() {
    let bar = ProgressBarWidget::new(50);
    bar.set_progress(75);

    assert_eq!(75, bar.get_max_steps());
    assert_eq!(75, bar.get_progress());
}

#[test]
fn testSetProgressNegativeClampsToZero() {
    let bar = ProgressBarWidget::new(100);
    bar.set_progress(50);
    bar.set_progress(-10);

    assert_eq!(0, bar.get_progress());
}

#[test]
fn testFinish() {
    let bar = ProgressBarWidget::new(100);
    bar.advance(30);
    bar.finish();

    assert_eq!(100, bar.get_progress());
    assert!((1.0 - bar.get_progress_percent()).abs() <= 0.001);
    assert!(!bar.is_running());
}

#[test]
fn testFinishIndeterminate() {
    let bar = ProgressBarWidget::new(0);
    bar.advance(42);
    bar.finish();

    assert_eq!(42, bar.get_max_steps());
    assert_eq!(42, bar.get_progress());
    assert!(!bar.is_running());
}

#[test]
fn testStartResetsState() {
    let bar = ProgressBarWidget::new(100);
    bar.advance(50);
    bar.start(Some(200), 10);

    assert_eq!(200, bar.get_max_steps());
    assert_eq!(10, bar.get_progress());
    assert!(bar.is_running());
}

#[test]
fn testStartKeepsMaxIfNull() {
    let bar = ProgressBarWidget::new(100);
    bar.start(None, 0);

    assert_eq!(100, bar.get_max_steps());
    assert_eq!(0, bar.get_progress());
}

#[test]
fn testStartAtNegativeStepClampsToZero() {
    let bar = ProgressBarWidget::new(100);
    bar.start(None, -5);

    assert_eq!(0, bar.get_progress());

    bar.advance(1);
    assert_eq!(1, bar.get_progress());
}

#[test]
fn testBarWidth() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(40);

    assert_eq!(40, bar.get_bar_width());
}

#[test]
fn testBarWidthMinimumIsOne() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(0);

    assert_eq!(1, bar.get_bar_width());
}

#[test]
fn testBarCharacters() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_character("=");
    bar.set_empty_bar_character("-");
    bar.set_progress_character(">");

    assert_eq!(b"=".to_vec(), bar.get_bar_character());
    assert_eq!(b"-".to_vec(), bar.get_empty_bar_character());
    assert_eq!(b">".to_vec(), bar.get_progress_character());
}

#[test]
fn testFormat() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("Progress: %percent%%");

    assert_eq!(b"Progress: %percent%%".to_vec(), bar.get_format());
}

#[test]
fn testMessages() {
    let bar = ProgressBarWidget::new(100);
    bar.set_message("Downloading files...", "message");

    assert_eq!(
        Some(b"Downloading files...".to_vec()),
        bar.get_message("message")
    );
    assert_eq!(None, bar.get_message("other"));
}

#[test]
fn testNamedMessages() {
    let bar = ProgressBarWidget::new(100);
    bar.set_message("file.txt", "filename");

    assert_eq!(Some(b"file.txt".to_vec()), bar.get_message("filename"));
}

#[test]
fn testRenderDeterminate() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(10);
    bar.set_bar_character("=");
    bar.set_empty_bar_character("-");
    bar.set_progress_character(">");

    bar.set_progress(50);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("50/100", content);
    assert_contains("50%", content);
    assert_contains("=====", content);
    assert_contains(">", content);
    assert_contains("----", content);
}

#[test]
fn testRenderComplete() {
    let bar = ProgressBarWidget::new(10);
    bar.set_bar_width(10);
    bar.set_bar_character("=");
    bar.set_empty_bar_character("-");
    bar.set_progress_character(">");

    bar.set_progress(10);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    // At 100%, no empty bar characters
    assert_contains("100%", content);
    assert_contains("==========", content);
    assert_not_contains("-", content);
}

#[test]
fn testRenderIndeterminate() {
    let bar = ProgressBarWidget::new(0);
    bar.set_bar_width(10);

    bar.advance(3);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    // Should show current count, no percentage or max
    assert_contains("3", content);
    assert_not_contains("%", content);
}

#[test]
fn testRenderWithMessagePlaceholder() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%message% %percent%%");
    bar.set_message("Installing...", "message");

    bar.set_progress(25);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("Installing...", content);
    assert_contains("25%", content);
}

#[test]
fn testAMessageWithLineBreaksStaysOnOneRow() {
    let bar = ProgressBarWidget::with(10, Some("%message% %filename% [%bar%]"));
    bar.set_bar_width(4);
    bar.set_bar_character("=");
    bar.set_empty_bar_character("-");
    bar.set_message("one\r\ntwo", "message");
    bar.set_message("three\n\nfour", "filename");
    let lines: Vec<Vec<u8>> = render(&bar, 30, 24)
        .iter()
        .map(|line| AnsiUtils::strip_ansi_codes(line))
        .collect();

    assert_eq!(vec![b"one two three four [----]     ".to_vec()], lines);
}

#[test]
fn testCustomPlaceholderFormatter() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%custom%");
    bar.set_placeholder_formatter("custom", |b| {
        format!("step-{}", b.get_progress()).into_bytes()
    });

    bar.set_progress(7);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("step-7", content);
}

#[test]
fn testDefaultPlaceholderFormatter() {
    ProgressBarWidget::set_default_placeholder_formatter("global_test", |b| {
        format!("G{}", b.get_progress()).into_bytes()
    });

    let bar = ProgressBarWidget::new(100);
    bar.set_format("%global_test%");
    bar.set_progress(5);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("G5", content);
}

#[test]
fn testInstanceFormatterOverridesDefault() {
    ProgressBarWidget::set_default_placeholder_formatter("override_test", |_| b"DEFAULT".to_vec());

    let bar = ProgressBarWidget::new(100);
    bar.set_format("%override_test%");
    bar.set_placeholder_formatter("override_test", |_| b"INSTANCE".to_vec());

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("INSTANCE", content);
    assert_not_contains("DEFAULT", content);
}

#[test]
fn testUnknownPlaceholderLeftAsIs() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%nonexistent%");

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    assert_contains("%nonexistent%", content);
}

#[test]
fn testSetMaxStepsToZeroMakesIndeterminate() {
    let bar = ProgressBarWidget::new(100);
    assert_eq!(100, bar.get_max_steps());

    bar.set_max_steps(0);
    assert_eq!(0, bar.get_max_steps());
}

#[test]
fn testNegativeMaxStepsMakesIndeterminate() {
    let bar = ProgressBarWidget::new(-1);
    bar.start(None, 0);
    bar.tick();
    assert_eq!(1, bar.get_progress());

    let bar = ProgressBarWidget::new(100);
    bar.set_max_steps(-1);
    bar.advance(3);
    assert_eq!(0, bar.get_max_steps());
    assert_eq!(0.0, bar.get_progress_percent());
}

#[test]
fn testSetMaxStepsUpdatesPercent() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(10);
    bar.set_progress(50);

    bar.set_max_steps(200);
    assert_eq!(0.25, bar.get_progress_percent());
    let content = render(&bar, 80, 24).swap_remove(0);
    assert_contains("50/200", &content);
    assert_contains(" 25%", &content);

    bar.set_max_steps(10);
    assert_eq!(10, bar.get_max_steps());
    assert_eq!(1.0, bar.get_progress_percent());
    assert_eq!(10, bar.get_bar_offset());

    bar.set_max_steps(0);
    assert_eq!(0.0, bar.get_progress_percent());
}

#[test]
fn testStepWidth() {
    let bar = ProgressBarWidget::new(1000);

    assert_eq!(4, bar.get_step_width());
}

#[test]
fn testStepWidthIndeterminate() {
    let bar = ProgressBarWidget::new(0);

    assert_eq!(4, bar.get_step_width());
}

#[test]
fn testBarOffset() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(20);
    bar.set_progress(50);

    assert_eq!(10, bar.get_bar_offset());
}

#[test]
fn testBarOffsetIndeterminate() {
    let bar = ProgressBarWidget::new(0);
    bar.set_bar_width(10);
    bar.advance(13);

    // 13 % 10 = 3
    assert_eq!(3, bar.get_bar_offset());
}

#[test]
fn testFormatSpecifiers() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%percent:3s%%");
    bar.set_progress(5);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    // %3s should right-pad "5" to "  5"
    assert_contains("  5%", content);
}

#[test]
fn testLineFillsAvailableWidth() {
    let bar = ProgressBarWidget::new(100);
    bar.set_progress(50);

    let lines = render(&bar, 60, 24);
    let content = &lines[0];

    // The rendered line should be padded to 60 columns
    let visible_width = plain_width(content);
    assert_eq!(60, visible_width);
}

#[test]
fn testTickWhenNotRunningReturnsFalse() {
    let bar = ProgressBarWidget::new(100);
    bar.finish();

    assert!(!bar.tick());
}

#[test]
fn testTickWhenRunningReturnsTrue() {
    let bar = ProgressBarWidget::new(100);
    bar.start(None, 0);

    assert!(bar.tick());
}

#[test]
fn testTickAdvancesIndeterminateBar() {
    let bar = ProgressBarWidget::new(0);
    bar.set_bar_width(10);
    bar.start(None, 0);

    let mut offsets = vec![bar.get_bar_offset()];
    for _ in 0..5 {
        bar.tick();
        offsets.push(bar.get_bar_offset());
    }

    assert_eq!(vec![0, 1, 2, 3, 4, 5], offsets);
}

#[test]
fn testTickDoesNotAdvanceDeterminateBar() {
    let bar = ProgressBarWidget::new(100);
    bar.set_progress(42);
    bar.start(None, 42);

    let before = bar.get_progress();
    bar.tick();
    bar.tick();

    assert_eq!(before, bar.get_progress());
}

#[test]
fn testSubElementStylesFromStylesheet() {
    let terminal = terminal(80, 24);
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(10);
    bar.set_progress(50);

    let stylesheet = StyleSheet::new([
        (
            format!("{}::bar-fill", ProgressBarWidget::CLASS),
            Style::new().with_bold(true),
        ),
        (
            format!("{}::bar-empty", ProgressBarWidget::CLASS),
            Style::new().with_dim(true),
        ),
    ]);

    let tui = Tui::with(
        terminal,
        TuiOptions {
            style_sheet: Some(stylesheet),
            ..TuiOptions::default()
        },
    )
    .unwrap();
    tui.add(bar.clone());

    let lines = render(&bar, 80, 24);
    let content = lines.concat();

    // Bold for fill, dim for empty
    assert_contains(b"\x1b[1m", &content);
    assert_contains(b"\x1b[2m", &content);
}

#[test]
fn testRenderBarShrinkingToFitWidth() {
    let bar = ProgressBarWidget::new(100);
    bar.set_bar_width(50);
    bar.set_bar_character("=");
    bar.set_empty_bar_character("-");
    bar.set_progress_character("");
    bar.set_progress(50);

    // Render in a very narrow width
    let lines = render(&bar, 40, 24);
    let content = &lines[0];

    // Should not exceed 40 columns
    let visible_width = plain_width(content);
    assert!(visible_width <= 40);
}

/// The bar can only give back as many columns as it owns; anything left
/// over has to be cut off the line, or the Renderer rejects it.
#[test]
fn testRenderNeverExceedsTheAvailableWidth() {
    for columns in [40, 20, 15, 14, 10, 5, 1] {
        let bar = ProgressBarWidget::new(10);
        bar.set_progress(3);

        let line = render(&bar, columns, 24).swap_remove(0);

        assert!(
            i64::try_from(AnsiUtils::visible_width(&line)).unwrap() <= columns,
            "Line fits in {columns} columns."
        );
    }
}

#[test]
fn testRenderInATerminalTooNarrowForTheBar() {
    let terminal = terminal(12, 6);
    let tui = Tui::new(terminal);
    let bar = ProgressBarWidget::new(10);
    tui.add(bar.clone());
    bar.set_progress(3);

    tui.process_render().unwrap();

    assert!(AnsiUtils::visible_width(&render(&bar, 12, 6)[0]) <= 12);
}

/// `setBarWidth()` is a number of columns, so it has to hold whatever the
/// bar is drawn with.
#[rstest]
#[case::defaults(None, None, None)]
#[case::ascii(Some("="), Some("-"), None)]
#[case::wide_bar_characters(Some("日"), Some("本"), None)]
#[case::wide_progress_character(None, None, Some("👉"))]
#[case::two_character_progress(None, None, Some("=>"))]
#[case::wide_everything(Some("日"), Some("本"), Some("👉"))]
fn testTheBarIsAsWideAsItWasAskedToBe(
    #[case] bar: Option<&str>,
    #[case] empty: Option<&str>,
    #[case] progress: Option<&str>,
) {
    let widget = ProgressBarWidget::new(10);
    widget.set_bar_width(10);
    widget.set_progress(5);
    if let Some(bar) = bar {
        widget.set_bar_character(bar);
    }
    if let Some(empty) = empty {
        widget.set_empty_bar_character(empty);
    }
    if let Some(progress) = progress {
        widget.set_progress_character(progress);
    }

    let plain = AnsiUtils::strip_ansi_codes(&render(&widget, 200, 4)[0]);
    // preg_match('/\[(.*)\]/u'): from the first `[` to the last `]`
    let open = plain.iter().position(|&b| b == b'[');
    let close = plain.iter().rposition(|&b| b == b']');
    let (Some(open), Some(close)) = (open, close) else {
        panic!("no bar in {:?}", show(&plain));
    };
    assert!(open < close);
    assert_eq!(10, AnsiUtils::visible_width(&plain[open + 1..close]));
}

#[test]
fn testMemoryPlaceholder() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%memory%");

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    // Should contain a memory measurement unit
    assert!(
        contains(content, "MiB")
            || contains(content, "GiB")
            || contains(content, "KiB")
            || contains(content, "B"),
        "Memory placeholder should show a unit"
    );
}

#[test]
fn testElapsedPlaceholder() {
    let bar = ProgressBarWidget::new(100);
    bar.set_format("%elapsed%");
    bar.start(None, 0);

    let lines = render(&bar, 80, 24);
    let content = &lines[0];

    // Should contain time like "0:00"
    // assertMatchesRegularExpression('/\d+:\d{2}/')
    let matches = content.windows(4).any(|w| {
        w[0].is_ascii_digit() && w[1] == b':' && w[2].is_ascii_digit() && w[3].is_ascii_digit()
    });
    assert!(
        matches,
        "{:?} does not match /\\d+:\\d{{2}}/",
        show(content)
    );
}

#[test]
fn testPercentAtZeroMax() {
    let bar = ProgressBarWidget::new(0);
    // Zero max → percent is 0 (indeterminate)
    assert_eq!(0.0, bar.get_progress_percent());
}

#[test]
fn testEstimatedAndRemainingAtZeroStep() {
    let bar = ProgressBarWidget::new(100);

    assert_eq!(0.0, bar.get_estimated());
    assert_eq!(0.0, bar.get_remaining());
}

#[test]
fn testGetRemainingIndeterminate() {
    let bar = ProgressBarWidget::new(0);
    bar.advance(10);

    assert_eq!(0.0, bar.get_remaining());
}

#[test]
fn testFormatConstants() {
    // Verify format constants contain expected placeholders
    assert_contains("%bar%", ProgressBarWidget::FORMAT_NORMAL);
    assert_contains("%percent:", ProgressBarWidget::FORMAT_NORMAL);
    assert_contains("%current%", ProgressBarWidget::FORMAT_NORMAL);
    assert_contains("%max%", ProgressBarWidget::FORMAT_NORMAL);

    assert_contains("%bar%", ProgressBarWidget::FORMAT_INDETERMINATE);
    assert_not_contains("%percent%", ProgressBarWidget::FORMAT_INDETERMINATE);
    assert_not_contains("%max%", ProgressBarWidget::FORMAT_INDETERMINATE);

    assert_contains("%elapsed:", ProgressBarWidget::FORMAT_VERBOSE);
    assert_contains("%estimated:", ProgressBarWidget::FORMAT_VERY_VERBOSE);
    assert_contains("%memory:", ProgressBarWidget::FORMAT_DEBUG);
}

#[test]
fn testAttachResumesScheduledTickWhenRunning() {
    let terminal = terminal(80, 24);
    let tui = Tui::new(terminal);
    let bar = ProgressBarWidget::new(100);
    bar.start(None, 0);
    tui.add(bar.clone());

    assert!(get_scheduled_tick_id(&bar).is_some());
}

#[test]
fn testDetachClearsScheduledTickId() {
    let terminal = terminal(80, 24);
    let tui = Tui::new(terminal);
    let bar = ProgressBarWidget::new(100);
    bar.start(None, 0);
    let widget: WidgetRef = bar.clone();
    tui.add(widget.clone());
    assert!(get_scheduled_tick_id(&bar).is_some());

    tui.remove(&widget);
    assert!(get_scheduled_tick_id(&bar).is_none());
}

/// The private `$scheduledTickId`, which upstream reads by reflection.
fn get_scheduled_tick_id(bar: &ProgressBarWidget) -> Option<String> {
    bar.scheduled_tick().get_scheduled_tick_id()
}
