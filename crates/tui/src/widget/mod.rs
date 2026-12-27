//! `Symfony\Component\Tui\Widget`: the widgets.
//!
//! Upstream: none

pub mod abstract_widget;
pub mod bracketed_paste_trait;
pub mod cancellable_loader_widget;
pub mod collapsible_widget;
pub mod container_widget;
pub mod editor;
pub mod editor_widget;
pub mod figlet;
pub mod focusable_interface;
pub mod focusable_trait;
pub mod input_widget;
pub mod key_binding_widget;
pub mod keybindings_trait;
pub mod loader_widget;
pub mod markdown;
pub mod markdown_widget;
pub mod parent_interface;
pub mod progress_bar_widget;
pub mod quitable_trait;
pub mod scheduled_tick_trait;
pub mod select_list_widget;
pub mod setting_item;
pub mod settings_list_widget;
pub mod tab_item;
pub mod tab_position;
pub mod tabs_widget;
pub mod text_widget;
pub mod util;
pub mod vertically_expandable_interface;
pub mod widget_container_interface;
pub mod widget_context;
pub mod widget_tree;

pub use abstract_widget::{
    AbstractWidget, Lines, SharedListener, Widget, WidgetRef, downcast, same_widget,
};
pub use bracketed_paste_trait::BracketedPasteTrait;
pub use cancellable_loader_widget::CancellableLoaderWidget;
pub use collapsible_widget::{CollapsibleOptions, CollapsibleWidget};
pub use container_widget::ContainerWidget;
pub use editor_widget::EditorWidget;
pub use focusable_interface::{FocusableInterface, InputCallback};
pub use focusable_trait::FocusableTrait;
pub use input_widget::InputWidget;
pub use key_binding_widget::KeyBindingWidget;
pub use keybindings_trait::{KeybindingLabels, KeybindingsTrait};
pub use loader_widget::LoaderWidget;
pub use markdown_widget::{Highlighter, MarkdownWidget};
pub use parent_interface::ParentInterface;
pub use progress_bar_widget::ProgressBarWidget;
pub use quitable_trait::QuitableTrait;
pub use scheduled_tick_trait::ScheduledTickTrait;
pub use select_list_widget::{SelectItem, SelectListWidget};
pub use setting_item::SettingItem;
pub use settings_list_widget::SettingsListWidget;
pub use tab_item::TabItem;
pub use tab_position::TabPosition;
pub use tabs_widget::TabsWidget;
pub use text_widget::TextWidget;
pub use vertically_expandable_interface::VerticallyExpandableInterface;
pub use widget_container_interface::WidgetContainerInterface;
pub use widget_context::WidgetContext;
pub use widget_tree::WidgetTree;
