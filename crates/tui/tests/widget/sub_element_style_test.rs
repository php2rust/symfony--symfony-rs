//! Upstream: symfony/tui Tests/Widget/SubElementStyleTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::{ScreenBuffer, VirtualTerminal};
use php2rs_rustfony_tui::widget::{
    AbstractWidget, ContainerWidget, Lines, ProgressBarWidget, Widget, WidgetRef,
};
use php2rs_rustfony_tui::{Result, Tui};

use crate::support::assert_contains;

/// `SubElementWidget`: renders `[K] rest`, the `K` as its `key` element.
struct SubElementWidget {
    base: AbstractWidget,
}

impl SubElementWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Widget\\SubElementWidget";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
        })
    }
}

impl Widget for SubElementWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        let this: &dyn Widget = self;
        let mut line = b"[".to_vec();
        line.extend(this.apply_element("key", b"K"));
        line.extend_from_slice(b"] rest");
        Ok(vec![line])
    }
}

/// `new VirtualTerminal(20, 3)`.
fn terminal() -> Rc<RefCell<VirtualTerminal>> {
    Rc::new(RefCell::new(VirtualTerminal::new(20, 3, false)))
}

/// The first line of the styled screen the terminal's output draws.
fn first_styled_line(terminal: &Rc<RefCell<VirtualTerminal>>) -> Vec<u8> {
    let mut screen = ScreenBuffer::new(20, 3);
    screen.write(terminal.borrow().get_output());

    let styled = screen.get_styled_screen();
    styled
        .split(|&b| b == b'\n')
        .next()
        .unwrap_or_default()
        .to_vec()
}

#[test]
fn testTheTextAfterASubElementKeepsTheWidgetStyle() {
    let terminal = terminal();
    let tui = Tui::new(terminal.clone());
    tui.add_style_sheet(&StyleSheet::new([
        (
            SubElementWidget::CLASS.to_owned(),
            Style::new().with_color("red").unwrap(),
        ),
        (
            format!("{}::key", SubElementWidget::CLASS),
            Style::new().with_color("blue").unwrap(),
        ),
    ]));
    let widget: WidgetRef = SubElementWidget::new();
    tui.add(widget);
    tui.start();
    tui.process_render().unwrap();

    // "[K] rest": the key in blue, the rest of the line still in red, like before the key
    let line = first_styled_line(&terminal);
    assert_contains(b"\x1b[34mK", &line);
    assert_contains(b"\x1b[31m] rest", &line);
}

#[test]
fn testTheTextAfterASubElementKeepsTheStyleOfTheContainer() {
    let terminal = terminal();
    let tui = Tui::new(terminal.clone());
    tui.add_style_sheet(&StyleSheet::new([
        (".box".to_owned(), Style::new().with_color("red").unwrap()),
        (
            format!("{}::key", SubElementWidget::CLASS),
            Style::new().with_color("blue").unwrap(),
        ),
    ]));
    let r#box = ContainerWidget::new();
    r#box.base().add_style_class("box");
    r#box.add(SubElementWidget::new());
    tui.add(r#box);
    tui.start();
    tui.process_render().unwrap();

    let line = first_styled_line(&terminal);
    assert_contains(b"\x1b[34mK", &line);
    assert_contains(b"\x1b[31m] rest", &line);
}

#[test]
fn testTheTextAfterASubElementThatCancelsTheBackgroundKeepsTheBackgroundOfTheContainer() {
    let terminal = terminal();
    let tui = Tui::new(terminal.clone());
    tui.add_style_sheet(&StyleSheet::new([
        (
            ".box".to_owned(),
            Style::new().with_background("blue").unwrap(),
        ),
        (
            format!("{}::key", SubElementWidget::CLASS),
            Style::new()
                .with_color("yellow")
                .unwrap()
                .with_background("default")
                .unwrap(),
        ),
    ]));
    let r#box = ContainerWidget::new();
    r#box.base().add_style_class("box");
    r#box.add(SubElementWidget::new());
    tui.add(r#box);
    tui.start();
    tui.process_render().unwrap();

    let line = first_styled_line(&terminal);
    assert_contains(b"\x1b[33mK", &line);
    assert_contains(b"\x1b[44m] rest", &line);
}

#[test]
fn testTheTextAfterANestedSubElementKeepsTheStyleOfTheOuterOne() {
    let terminal = terminal();
    let tui = Tui::new(terminal.clone());
    tui.add_style_sheet(&StyleSheet::new([
        (
            ProgressBarWidget::CLASS.to_owned(),
            Style::new().with_color("red").unwrap(),
        ),
        (
            format!("{}::text", ProgressBarWidget::CLASS),
            Style::new().with_color("yellow").unwrap(),
        ),
        (
            format!("{}::bar-fill", ProgressBarWidget::CLASS),
            Style::new().with_color("green").unwrap(),
        ),
        (
            format!("{}::bar-empty", ProgressBarWidget::CLASS),
            Style::new().with_color("blue").unwrap(),
        ),
    ]));
    let progress_bar = ProgressBarWidget::with(10, Some("[%bar%] done"));
    progress_bar.set_bar_width(4);
    progress_bar.set_progress(5);
    tui.add(progress_bar);
    tui.start();
    tui.process_render().unwrap();

    let line = first_styled_line(&terminal);
    assert_contains(b"\x1b[33m] done", &line);
}
