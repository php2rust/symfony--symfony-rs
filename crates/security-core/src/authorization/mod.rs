//! Port of Symfony\Component\Security\Core\Authorization.
//!
//! Upstream: none

pub mod access_decision;
pub mod access_decision_manager;
pub mod authorization_checker;
pub mod strategy;
pub mod traceable_access_decision_manager;
pub mod voter;

pub use access_decision::AccessDecision;
pub use access_decision_manager::{AccessDecisionManager, AccessDecisionManagerInterface};
pub use authorization_checker::{
    AuthorizationChecker, AuthorizationCheckerInterface, UserAuthorizationCheckerInterface,
};
pub use traceable_access_decision_manager::TraceableAccessDecisionManager;
