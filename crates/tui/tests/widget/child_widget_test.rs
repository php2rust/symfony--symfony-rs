//! Upstream: symfony/tui Tests/Widget/ChildWidgetTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::Result;
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::widget::{
    AbstractWidget, Lines, TextWidget, Widget, WidgetRef, same_widget,
};

/// `ChildWidgetTest_Owner`. Its `own()` and `release()` are the base
/// class's `attachChild()` and `detachChild()`, which are public here.
struct Owner {
    base: AbstractWidget,
}

impl Owner {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Widget\\ChildWidgetTest_Owner";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
        })
    }

    fn own(&self, child: &WidgetRef) {
        self.base.attach_child(child);
    }

    fn release(&self, child: &WidgetRef) {
        self.base.detach_child(child);
    }
}

impl Widget for Owner {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(Vec::new())
    }
}

#[test]
fn testAttachChildSetsTheParent() {
    let parent = Owner::new();
    let child: WidgetRef = TextWidget::new("child");

    assert!(child.base().get_parent().is_none());

    parent.own(&child);

    assert!(same_widget(
        &(parent as WidgetRef),
        &child.base().get_parent().unwrap()
    ));
}

#[test]
fn testDetachChildClearsTheParent() {
    let parent = Owner::new();
    let child: WidgetRef = TextWidget::new("child");

    parent.own(&child);
    parent.release(&child);

    assert!(child.base().get_parent().is_none());
}

#[test]
fn testChildrenCanBeWiredBeforeTheOwnerIsAttached() {
    let parent = Owner::new();
    let child: WidgetRef = TextWidget::new("child");

    assert!(parent.base().get_context().is_none());

    parent.own(&child);
    parent.release(&child);
}
