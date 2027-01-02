//! The static properties of `Request` that a kernel gives back at each
//! PHP request ([`RequestSettings`]).
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::request::{Request, RequestSettings};

/// The settings after the boot of a kernel, in a new PHP request.
fn settings() -> RequestSettings {
    Request::set_trusted_proxies(["192.0.2.1"], Request::HEADER_X_FORWARDED_FOR).unwrap();
    Request::set_trusted_hosts(["^shop\\.example$"]).unwrap();
    Request::enable_http_method_parameter_override();
    Request::set_allowed_http_method_override(Some(["PUT"])).unwrap();
    let settings = RequestSettings::of_kernel();
    Request::reset_statics();
    settings
}

#[test]
fn a_new_php_request_gets_the_settings() {
    assert!(settings().restore());

    assert_eq!(
        Request::get_trusted_proxies(),
        [PhpString::from("192.0.2.1")]
    );
    assert_eq!(
        Request::get_trusted_header_set(),
        Request::HEADER_X_FORWARDED_FOR
    );
    assert!(Request::get_http_method_parameter_override());
    assert_eq!(
        Request::get_allowed_http_method_override(),
        Some(vec![PhpString::from("PUT")])
    );
}

#[test]
fn a_host_that_is_not_trusted_is_refused() {
    settings().restore();
    let mut request = Request::create("http://other.example/").unwrap();
    assert!(request.get_host().is_err());
}

#[test]
fn a_change_of_the_program_stays() {
    let settings = settings();
    Request::set_trusted_proxies(["192.0.2.9"], Request::HEADER_FORWARDED).unwrap();

    settings.restore();

    assert_eq!(
        Request::get_trusted_proxies(),
        [PhpString::from("192.0.2.9")]
    );
}

#[test]
fn the_settings_come_back_one_time_in_a_php_request() {
    let settings = settings();
    settings.restore();
    Request::set_trusted_proxies(Vec::<PhpString>::new(), -1).unwrap();

    assert!(!settings.restore());
}
