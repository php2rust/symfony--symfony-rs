//! Port of Symfony\Component\Security\Core\Authorization\Voter.
//!
//! Upstream: none

pub mod authenticated_voter;
pub mod closure_voter;
#[cfg(feature = "expression-language")]
pub mod expression_voter;
pub mod role_voter;
#[cfg(feature = "event-dispatcher")]
pub mod traceable_voter;
#[expect(
    clippy::module_inception,
    reason = "the PHP class Voter in the namespace Voter"
)]
pub mod voter;
pub mod voter_interface;
pub mod voter_object;

pub use authenticated_voter::AuthenticatedVoter;
pub use closure_voter::ClosureVoter;
pub use role_voter::RoleVoter;
pub use voter::Voter;
pub use voter_interface::{CacheableVoterInterface, Vote, VoterInterface};
pub use voter_object::VoterObject;
