//! Port of the `Action` namespace of symfony/microsoft-teams-notifier:
//! `ActionInterface` and `ActionCardCompatibleActionInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/ActionInterface.php Action/ActionCardCompatibleActionInterface.php

use php2rs_compatibility_tools::value::PhpArray;

pub mod action_card;
pub mod element;
pub mod http_post_action;
pub mod input;
pub mod invoke_add_in_command_action;
pub mod open_uri_action;

pub use action_card::ActionCard;
pub use http_post_action::HttpPostAction;
pub use invoke_add_in_command_action::InvokeAddInCommandAction;
pub use open_uri_action::OpenUriAction;

/// `interface ActionInterface`.
pub trait ActionInterface {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `interface ActionCardCompatibleActionInterface extends ActionInterface`.
pub trait ActionCardCompatibleActionInterface: ActionInterface {}
