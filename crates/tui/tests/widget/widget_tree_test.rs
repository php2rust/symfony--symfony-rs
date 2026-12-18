//! Upstream: symfony/tui Tests/Widget/WidgetTreeTest.php

use std::cell::RefCell;
use std::rc::Rc;

use symfony_tui::Tui;
use symfony_tui::focus::FocusManager;
use symfony_tui::input::Keybindings;
use symfony_tui::render::{RenderRequestorInterface, Renderer};
use symfony_tui::terminal::{SharedTerminal, VirtualTerminal};
use symfony_tui::widget::{ContainerWidget, TextWidget, Widget, WidgetRef, WidgetTree};

/// `$this->createStub(RenderRequestorInterface::class)`.
struct RenderRequestorStub;

impl RenderRequestorInterface for RenderRequestorStub {
    fn request_render(&self, _force: bool) {}

    fn process_render(&self) -> symfony_tui::Result<()> {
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
