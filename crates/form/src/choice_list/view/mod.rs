//! The views of a choice list, as templates read them. They are PHP
//! objects ([`php2rs_compatibility_tools::value::PhpObject`]) with public properties, so a view
//! array holds them as values.
//!
//! Upstream: none

pub mod choice_group_view;
pub mod choice_list_view;
pub mod choice_view;

pub use choice_group_view::ChoiceGroupView;
pub use choice_list_view::{ChoiceListView, ChoiceListViewRef};
pub use choice_view::ChoiceView;
