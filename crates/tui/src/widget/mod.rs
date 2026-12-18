//! `Symfony\Component\Tui\Widget`: the widgets.
//!
//! Upstream: none

pub mod abstract_widget;
pub mod container_widget;
pub mod figlet;
pub mod focusable_interface;
pub mod focusable_trait;
pub mod keybindings_trait;
pub mod parent_interface;
pub mod text_widget;
pub mod util;
pub mod vertically_expandable_interface;
pub mod widget_container_interface;
pub mod widget_context;
pub mod widget_tree;

pub use abstract_widget::{AbstractWidget, Lines, Widget, WidgetRef, downcast, same_widget};
pub use container_widget::ContainerWidget;
pub use focusable_interface::{FocusableInterface, InputCallback};
pub use focusable_trait::FocusableTrait;
pub use keybindings_trait::KeybindingsTrait;
pub use parent_interface::ParentInterface;
pub use text_widget::TextWidget;
pub use vertically_expandable_interface::VerticallyExpandableInterface;
pub use widget_container_interface::WidgetContainerInterface;
pub use widget_context::WidgetContext;
pub use widget_tree::WidgetTree;
