//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]
#![allow(
    clippy::unwrap_used,
    reason = "a helper of the tests stops the test that calls it"
)]

mod dependency_injection;
mod event_listener;
mod generic_link_provider_test;
mod http_header_parser_test;
mod http_header_serializer_test;
mod json_linkset_parser_test;
mod json_linkset_serializer_test;
mod link_template_header_parser_test;
mod link_template_header_serializer_test;
mod link_test;
mod objects_recorded;
mod web_link_bundle_test;

use std::time::{Duration, Instant};

/// `testParseTimeGrowsLinearly()`: `parse` takes less than 4 times as long
/// for the long input as for 16 short ones; quadratic parsing takes 16 times
/// longer.
fn assert_time_grows_linearly(parse: impl Fn(&str), input: &str, sixteen_times_longer: &str) {
    let time = |input: &str, times: usize| {
        let start = Instant::now();
        for _ in 0..times {
            parse(input);
        }
        start.elapsed()
    };
    let (mut short_time, mut long_time) = (Duration::MAX, Duration::MAX);
    for _ in 0..5 {
        short_time = short_time.min(time(input, 16));
        long_time = long_time.min(time(sixteen_times_longer, 1));
        if long_time < 4 * short_time {
            break;
        }
    }
    assert!(long_time < 4 * short_time, "{long_time:?} {short_time:?}");
}
