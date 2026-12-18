//! `Symfony\Component\Tui\Loop`: time steps for the TUI tick and for game
//! and animation loops.
//!
//! Upstream: none

pub mod adaptative_ticker;
pub mod fixed_step_accumulator;
pub mod loop_clock;
pub mod periodic_stepper;
pub mod tick_runtime_interface;
pub mod tick_scheduler;

pub use adaptative_ticker::AdaptativeTicker;
pub use fixed_step_accumulator::FixedStepAccumulator;
pub use loop_clock::LoopClock;
pub use periodic_stepper::PeriodicStepper;
pub use tick_runtime_interface::TickRuntimeInterface;
pub use tick_scheduler::TickScheduler;
