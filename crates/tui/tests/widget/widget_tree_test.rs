//! Upstream: symfony/tui Tests/Widget/WidgetTreeTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::event::{EventClass, SubmitEvent};
use php2rs_rustfony_tui::focus::FocusManager;
use php2rs_rustfony_tui::input::Keybindings;
use php2rs_rustfony_tui::render::{RenderRequestorInterface, Renderer};
use php2rs_rustfony_tui::terminal::{SharedTerminal, VirtualTerminal};
use php2rs_rustfony_tui::widget::abstract_widget::SharedListener;
use php2rs_rustfony_tui::widget::{
    ContainerWidget, InputWidget, TextWidget, Widget, WidgetRef, WidgetTree,
};

/// `$this->createStub(RenderRequestorInterface::class)`.
struct RenderRequestorStub;

impl RenderRequestorInterface for RenderRequestorStub {
    fn request_render(&self, _force: bool) {}

    fn process_render(&self) -> php2rs_rustfony_tui::Result<()> {
        Ok(())
    }
}

/// `setUp()`: the tree, with what it must outlive.
struct Fixture {
    tree: Rc<WidgetTree>,
    _tui: Rc<Tui>,
    _render_requestor: Rc<dyn RenderRequestorInterface>,
}

fn set_up() -> Fixture {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(Rc::clone(&terminal));
    let render_requestor: Rc<dyn RenderRequestorInterface> = Rc::new(RenderRequestorStub);
    let tree = WidgetTree::new(
        Rc::downgrade(&tui),
        Rc::new(Keybindings::default()),
        Rc::new(FocusManager::new(
            Rc::downgrade(&render_requestor),
            None,
            None,
            None,
        )),
        Renderer::new(),
        terminal,
        tui.get_event_dispatcher(),
    );

    Fixture {
        tree,
        _tui: tui,
        _render_requestor: render_requestor,
    }
}

#[test]
fn testSetRootDetachesPreviousRoot() {
    let f = set_up();
    let root1: WidgetRef = ContainerWidget::new();
    let root2: WidgetRef = ContainerWidget::new();

    f.tree.set_root(&root1);
    assert!(root1.base().get_context().is_some());

    f.tree.set_root(&root2);
    assert!(root1.base().get_context().is_none());
    assert!(root2.base().get_context().is_some());
}

#[test]
fn testAttachRecursivelyAttachesChildren() {
    let f = set_up();
    let container = ContainerWidget::new();
    let child1 = TextWidget::new("Child 1");
    let child2 = TextWidget::new("Child 2");
    container.add(child1.clone());
    container.add(child2.clone());

    f.tree.attach(&(container as WidgetRef), None);

    assert!(child1.base().get_context().is_some());
    assert!(child2.base().get_context().is_some());
}

#[test]
fn testDetachRecursivelyDetachesChildren() {
    let f = set_up();
    let container = ContainerWidget::new();
    let child1 = TextWidget::new("Child 1");
    let child2 = TextWidget::new("Child 2");
    container.add(child1.clone());
    container.add(child2.clone());
    let container: WidgetRef = container;

    f.tree.attach(&container, None);
    f.tree.detach(&container);

    assert!(container.base().get_context().is_none());
    assert!(child1.base().get_context().is_none());
    assert!(child2.base().get_context().is_none());
}

#[test]
fn testDetachSubtreeOnlyAffectsSubtree() {
    let f = set_up();
    let root = ContainerWidget::new();
    let child1 = TextWidget::new("Stay");
    let child2_container = ContainerWidget::new();
    let grandchild = TextWidget::new("Go");

    root.add(child1.clone());
    root.add(child2_container.clone());
    child2_container.add(grandchild.clone());

    f.tree.attach(&(root.clone() as WidgetRef), None);

    // Detach only the subtree
    f.tree.detach(&(child2_container.clone() as WidgetRef));

    assert!(root.base().get_context().is_some());
    assert!(child1.base().get_context().is_some());
    assert!(child2_container.base().get_context().is_none());
    assert!(grandchild.base().get_context().is_none());
}

#[test]
fn testDetachClearsParent() {
    let f = set_up();
    let parent: WidgetRef = ContainerWidget::new();
    let child: WidgetRef = TextWidget::new("Hello");

    f.tree.attach(&child, Some(&parent));
    f.tree.detach(&child);

    assert!(child.base().get_parent().is_none());
}

fn tui() -> Rc<Tui> {
    Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(40, 10, false))))
}

/// `static function () use (&$count) { ++$count; }`, and its count.
fn counter() -> (Rc<Cell<i64>>, SharedListener<SubmitEvent>) {
    let count = Rc::new(Cell::new(0));
    let sink = Rc::clone(&count);
    (
        count,
        Rc::new(move |_: &mut SubmitEvent| sink.set(sink.get() + 1)),
    )
}

/// The listeners live on the widget and are dispatched from it, so taking
/// it out of the tree and putting it back must not unhook them.
#[test]
fn testListenersSurviveBeingRemovedFromTheTree() {
    let tui = tui();
    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();

    let submits = Rc::new(Cell::new(0));
    let sink = Rc::clone(&submits);
    input.on_submit(move |_| sink.set(sink.get() + 1));

    tui.add(input_ref.clone());
    input.handle_input(b"\r");
    assert_eq!(1, submits.get());

    tui.remove(&input_ref);
    tui.add(input_ref);
    input.handle_input(b"\r");

    assert_eq!(2, submits.get());
}

#[test]
fn testAWidgetOutOfTheTreeStillFiresItsListeners() {
    let tui = tui();
    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();

    let submits = Rc::new(Cell::new(0));
    let sink = Rc::clone(&submits);
    input.on_submit(move |_| sink.set(sink.get() + 1));

    tui.add(input_ref.clone());
    tui.remove(&input_ref);
    assert!(input.base().get_context().is_none());

    input.handle_input(b"\r");

    assert_eq!(1, submits.get());
}

#[test]
fn testOffRemovesASingleListener() {
    let tui = tui();
    let input = InputWidget::new();

    let (first, one) = counter();
    let (second, two) = counter();
    input.base().on_shared(&one);
    input.base().on_shared(&two);

    tui.add(input.clone());
    input.handle_input(b"\r");
    assert_eq!((1, 1), (first.get(), second.get()));

    input.base().off_listener(&one);
    input.handle_input(b"\r");

    assert_eq!(
        (1, 2),
        (first.get(), second.get()),
        "Only the listener that was passed is released."
    );
}

/// PHP compares two `$counter->increment(...)` as equal. In Rust, the clones
/// of one shared listener are equal.
#[test]
fn testOffRemovesAFirstClassCallable() {
    let tui = tui();
    let input = InputWidget::new();

    let (count, increment) = counter();
    input.base().on_shared(&Rc::clone(&increment));

    tui.add(input.clone());
    input.handle_input(b"\r");
    assert_eq!(1, count.get());

    input.base().off_listener(&increment);
    input.handle_input(b"\r");

    assert_eq!(1, count.get());
    assert!(!input.base().has_listeners(SubmitEvent::CLASS));
}

#[test]
fn testOffWithoutAListenerRemovesThemAll() {
    let tui = tui();
    let input = InputWidget::new();

    let submits = Rc::new(Cell::new(0));
    for _ in 0..2 {
        let sink = Rc::clone(&submits);
        input.on_submit(move |_| sink.set(sink.get() + 1));
    }

    tui.add(input.clone());
    input.handle_input(b"\r");
    assert_eq!(2, submits.get());

    input.base().off::<SubmitEvent>();
    input.handle_input(b"\r");

    assert_eq!(2, submits.get());
}

#[test]
fn testOffIsAcceptedForAnEventTypeThatWasNeverListenedTo() {
    let input = InputWidget::new();
    let (_, listener) = counter();

    assert!(std::ptr::eq(
        input.base(),
        input.base().off::<SubmitEvent>()
    ));
    assert!(std::ptr::eq(
        input.base(),
        input.base().off_listener(&listener)
    ));
}
