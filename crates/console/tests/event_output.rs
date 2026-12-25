//! `EventOutput`: what a listener writes to an event's output and to its
//! error output reaches the real ones.
//!
//! Upstream: none

use php2rs_rustfony_console::event::event_output::EventOutput;
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::{OutputInterface, VERBOSITY_VERBOSE};
use php2rs_rustfony_console::output::test_output::TestOutput;

#[test]
fn the_error_output_is_replayed_to_the_error_output() {
    let mut output = TestOutput::new(false, VERBOSITY_VERBOSE, None);
    let mut event_output = EventOutput::of(&mut output);
    assert!(event_output.has_error_output());
    event_output.writeln("out").unwrap();
    event_output
        .get_error_output()
        .expect("an error output")
        .writeln("error")
        .unwrap();
    assert_eq!("", output.get_display_contents());

    event_output.take().replay(&mut output).unwrap();
    assert_eq!("out\n", output.get_output_contents());
    assert_eq!("error\n", output.get_error_output_contents());

    // take() left nothing recorded
    event_output.replay(&mut output).unwrap();
    assert_eq!("out\nerror\n", output.get_display_contents());
}

#[test]
fn an_output_without_error_output_has_none() {
    let mut event_output = EventOutput::of(&mut NullOutput::new());
    assert!(!event_output.has_error_output());
    assert!(event_output.get_error_output().is_none());
}
