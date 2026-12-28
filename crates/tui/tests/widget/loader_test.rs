//! Upstream: symfony/tui Tests/Widget/LoaderTest.php

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{LoaderWidget, Widget, WidgetRef};
use php2rs_rustfony_tui::{Exception, Tui, TuiOptions};

use crate::support::{assert_contains, assert_not_contains, show};

/// The braille frames of the "dots" spinner.
const DOTS: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn render(loader: &LoaderWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    loader.render(&RenderContext::new(columns, rows)).unwrap()
}

/// `preg_match('/[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]/', $content)`.
fn has_dots_frame(content: &[u8]) -> bool {
    let content = String::from_utf8_lossy(content);
    DOTS.iter().any(|frame| content.contains(frame))
}

fn tui() -> Rc<Tui> {
    Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))))
}

#[test]
fn testRenderIncludesBlankLine() {
    let loader = LoaderWidget::with_message("Test");
    loader.start().unwrap();

    let lines = render(&loader, 80, 24);

    // First line should be blank, second line has the spinner + message
    assert_eq!(b"".to_vec(), lines[0]);
    assert_eq!(2, lines.len());
}

#[test]
fn testRenderIncludesSpinnerAndMessage() {
    let loader = LoaderWidget::with_message("Working...");
    loader.start().unwrap();

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    // Should contain the message
    assert_contains("Working...", &content);
    // Should contain a spinner character (one of the braille frames)
    assert!(
        has_dots_frame(&content),
        "Render output should contain a spinner frame"
    );
}

#[test]
fn testSubElementStylesFromStylesheet() {
    // Verify that LoaderWidget resolves ::spinner and ::message sub-elements
    // from the stylesheet when rendered with a Tui context
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let loader = LoaderWidget::with_message("Test");
    loader.start().unwrap();

    let stylesheet = StyleSheet::new([
        (
            format!("{}::spinner", LoaderWidget::CLASS),
            Style::new().with_bold(true),
        ),
        (
            format!("{}::message", LoaderWidget::CLASS),
            Style::new().with_underline(true),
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
    tui.add(loader.clone());

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    assert_contains("\x1b[1m", &content);
    assert_contains("\x1b[4m", &content);
    assert_contains("Test", &content);
}

#[test]
fn testSetSpinnerStyle() {
    let loader = LoaderWidget::with_message("Test");
    loader.start().unwrap();
    loader.set_spinner("line").unwrap();

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    assert_contains("-", &content);
    assert_contains("Test", &content);
}

#[test]
fn testUnknownSpinnerStyleThrows() {
    let loader = LoaderWidget::new();
    let Err(e) = loader.set_spinner("nope") else {
        panic!("expected an exception");
    };

    assert!(matches!(e, Exception::InvalidArgument(_)));
    assert_contains("Unknown loader style \"nope\".", e.message());
}

#[test]
fn testAddSpinnerStyle() {
    LoaderWidget::add_spinner("custom", &["A", "B", "C"]).unwrap();

    let loader = LoaderWidget::with_message("Test");
    loader.start().unwrap();
    loader.set_spinner("custom").unwrap();

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    assert_contains("A", &content);
    assert_contains("Test", &content);
}

#[test]
fn testAddSpinnerStyleRequiresAtLeastTwo() {
    let Err(e) = LoaderWidget::add_spinner("bad", &["X"]) else {
        panic!("expected an exception");
    };

    assert!(matches!(e, Exception::InvalidArgument(_)));
    assert_contains(
        "Must have at least 2 indicator frame characters.",
        e.message(),
    );
}

#[test]
fn testFinishedIndicatorShownAfterStop() {
    let loader = LoaderWidget::with_message("Done!");
    loader.set_finished_indicator("✔");
    loader.stop();

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    assert_contains("✔", &content);
    assert_contains("Done!", &content);
}

#[test]
fn testDefaultFinishedIndicatorRendersEmpty() {
    let loader = LoaderWidget::with_message("Test");
    loader.stop();

    let lines = render(&loader, 80, 24);

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testStartResetsFinishedState() {
    let loader = LoaderWidget::with_message("Test");
    loader.set_finished_indicator("✔");
    loader.stop();
    loader.start().unwrap();

    let lines = render(&loader, 80, 24);
    let content = lines.concat();

    // Should show spinner frame, not the finished indicator
    assert!(has_dots_frame(&content), "{}", show(&content));
    assert_not_contains("✔", &content);
}

#[test]
fn testTickAdvancesWithElapsedDelta() {
    let loader = LoaderWidget::with_message("Test");
    loader.set_spinner("line").unwrap();
    loader.set_interval_ms(80).unwrap();
    loader.start().unwrap();

    loader.tick(Some(0.24));
    assert_eq!(b"/".to_vec(), loader.get_spinner_frame());
}

#[test]
fn testSetIntervalMustBePositive() {
    let loader = LoaderWidget::new();

    let Err(e) = loader.set_interval_ms(0) else {
        panic!("expected an exception");
    };
    assert!(matches!(e, Exception::InvalidArgument(_)));
    assert_contains("Interval must be greater than 0", e.message());
}

#[test]
fn testAttachSchedulesTickWhenRunning() {
    let tui = tui();
    let loader = LoaderWidget::new();
    loader.start().unwrap();
    tui.add(loader.clone());

    assert!(get_scheduled_tick_id(&loader).is_some());
}

#[test]
fn testNotStartedLoaderDoesNotScheduleTickOnAttach() {
    let tui = tui();
    let loader = LoaderWidget::new();
    tui.add(loader.clone());

    assert_eq!(None, get_scheduled_tick_id(&loader));
    assert!(!loader.is_running());
}

#[test]
fn testDetachClearsScheduledTickId() {
    let tui = tui();
    let loader = LoaderWidget::new();
    loader.start().unwrap();
    tui.add(loader.clone());
    assert!(get_scheduled_tick_id(&loader).is_some());

    let widget: WidgetRef = loader.clone();
    tui.remove(&widget);
    assert_eq!(None, get_scheduled_tick_id(&loader));
}

#[test]
fn testSetIntervalReschedulesTickWhenRunningAndAttached() {
    let tui = tui();
    let loader = LoaderWidget::new();
    loader.start().unwrap();
    tui.add(loader.clone());

    let first_id = get_scheduled_tick_id(&loader);
    assert!(first_id.is_some());

    loader.set_interval_ms(120).unwrap();

    let second_id = get_scheduled_tick_id(&loader);
    assert!(second_id.is_some());
    assert_ne!(first_id, second_id);
}

#[test]
fn testAnimationResumesWhenAStoppedTuiStartsAgain() {
    let tui = tui();
    let loader = LoaderWidget::new();
    tui.add(loader.clone());
    loader.set_interval_ms(1).unwrap();
    loader.start().unwrap();
    tui.start();
    tui.stop();
    tui.start();
    let frame = loader.get_spinner_frame();

    std::thread::sleep(Duration::from_micros(2_000));
    tui.tick();

    assert_ne!(frame, loader.get_spinner_frame());
}

#[test]
fn testSetMessageStripsControlBytes() {
    let loader = LoaderWidget::with_message("init");
    loader.set_message("evil\x1b[31mred\x07bell");

    assert_eq!(b"evil[31mredbell".to_vec(), loader.get_message());
}

#[test]
fn testConstructorStripsControlBytes() {
    let loader = LoaderWidget::with_message("evil\x1b[31mred");

    assert_eq!(b"evil[31mred".to_vec(), loader.get_message());
}

#[test]
fn testAMessageWithLineBreaksStaysOnOneRow() {
    let loader = LoaderWidget::with_message("one\r\ntwo");
    loader.start().unwrap();
    let lines: Vec<Vec<u8>> = render(&loader, 20, 24)
        .iter()
        .map(|line| AnsiUtils::strip_ansi_codes(line))
        .collect();

    assert_eq!(
        vec![b"".to_vec(), "⠋ one two           ".as_bytes().to_vec()],
        lines
    );

    loader.set_message("three\n\nfour");
    let lines: Vec<Vec<u8>> = render(&loader, 20, 24)
        .iter()
        .map(|line| AnsiUtils::strip_ansi_codes(line))
        .collect();

    assert_eq!(
        vec![b"".to_vec(), "⠋ three four        ".as_bytes().to_vec()],
        lines
    );
}

/// The reflection on `$scheduledTickId`, through the Rust-only getter.
fn get_scheduled_tick_id(loader: &LoaderWidget) -> Option<String> {
    loader.scheduled_tick().get_scheduled_tick_id()
}
