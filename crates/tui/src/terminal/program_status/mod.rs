//! Port of `Symfony\Component\Tui\Terminal\ProgramStatus`: the Program
//! Status Protocol (OSC 7501).
//!
//! Upstream: none

pub mod program_block_kind;
pub mod program_state;
#[expect(
    clippy::module_inception,
    reason = "upstream's ProgramStatus/ProgramStatus.php"
)]
pub mod program_status;

pub use program_block_kind::ProgramBlockKind;
pub use program_state::ProgramState;
pub use program_status::{ProgramStatus, ProgramStatusOptions};
