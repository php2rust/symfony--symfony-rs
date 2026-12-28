//! DsnTest.php at symfony/translation v8.2.2. Names and assertions are
//! PHPUnit's; the providers' data sets are rstest cases (the user and
//! password of `testConstruct()` as one pair).
//!
//! Upstream: symfony/translation Tests/Provider/DsnTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::Class;
use php2rs_rustfony_translation::provider::Dsn;
use rstest::rstest;

fn options(pairs: &[(&str, &str)]) -> PhpArray {
    pairs
        .iter()
        .map(|(k, v)| (Key::from(*k), Value::from(*v)))
        .collect()
}

#[rstest]
#[case::simple_dsn("scheme://localhost", "scheme", "localhost", (None, None), None, &[], None)]
#[case::simple_dsn_including_at_sign_but_no_user_password_token("scheme://@localhost", "scheme", "localhost", (None, None), None, &[], None)]
#[case::simple_dsn_including_colon_sign_and_at_sign_but_no_user_password_token("scheme://:@localhost", "scheme", "localhost", (None, None), None, &[], None)]
#[case::simple_dsn_including_user_colon_sign_and_at_sign_but_no_password("scheme://user1:@localhost", "scheme", "localhost", (Some("user1"), None), None, &[], None)]
#[case::simple_dsn_including_colon_sign_password_and_at_sign_but_no_user("scheme://:pass@localhost", "scheme", "localhost", (None, Some("pass")), None, &[], None)]
#[case::dsn_with_user_and_pass("scheme://u$er:pa$s@localhost", "scheme", "localhost", (Some("u$er"), Some("pa$s")), None, &[], None)]
#[case::dsn_with_user_and_pass_and_custom_port("scheme://u$er:pa$s@localhost:8000", "scheme", "localhost", (Some("u$er"), Some("pa$s")), Some(8000), &[], None)]
#[case::dsn_with_user_and_pass_custom_port_and_custom_path("scheme://u$er:pa$s@localhost:8000/channel", "scheme", "localhost", (Some("u$er"), Some("pa$s")), Some(8000), &[], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_option("scheme://u$er:pa$s@localhost:8000/channel?from=FROM", "scheme", "localhost", (Some("u$er"), Some("pa$s")), Some(8000), &[("from", "FROM")], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_options("scheme://u$er:pa$s@localhost:8000/channel?from=FROM&to=TO", "scheme", "localhost", (Some("u$er"), Some("pa$s")), Some(8000), &[("from", "FROM"), ("to", "TO")], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_options_and_custom_options_keep_the_same_order("scheme://u$er:pa$s@localhost:8000/channel?to=TO&from=FROM", "scheme", "localhost", (Some("u$er"), Some("pa$s")), Some(8000), &[("to", "TO"), ("from", "FROM")], Some("/channel"))]
fn testConstruct(
    #[case] dsn_string: &str,
    #[case] scheme: &str,
    #[case] host: &str,
    #[case] (user, password): (Option<&str>, Option<&str>),
    #[case] port: Option<i64>,
    #[case] expected_options: &[(&str, &str)],
    #[case] path: Option<&str>,
) {
    let dsn = Dsn::new(dsn_string).unwrap();
    let text = |s: Option<&php2rs_compatibility_tools::value::PhpString>| {
        s.map(|s| s.to_string_lossy().into_owned())
    };
    assert_eq!(
        (
            dsn.get_original_dsn().to_string_lossy().into_owned(),
            dsn.get_scheme().to_string_lossy().into_owned(),
            dsn.get_host().to_string_lossy().into_owned(),
            text(dsn.get_user()),
            text(dsn.get_password()),
            dsn.get_port(None),
            text(dsn.get_path()),
            dsn.get_options().clone(),
        ),
        (
            dsn_string.to_owned(),
            scheme.to_owned(),
            host.to_owned(),
            user.map(str::to_owned),
            password.map(str::to_owned),
            port,
            path.map(str::to_owned),
            options(expected_options),
        )
    );
}

#[rstest]
#[case::data_set_0("some://", "The translation provider DSN is invalid.")]
#[case::data_set_1("//loco", "The translation provider DSN must contain a scheme.")]
#[case::data_set_2(
    "file:///some/path",
    "The translation provider DSN must contain a host (use \"default\" by default)."
)]
fn testInvalidDsn(#[case] dsn_string: &str, #[case] exception_message: &str) {
    let error = Dsn::new(dsn_string).unwrap_err();
    assert_eq!(
        (error.class(), error.get_message()),
        (&Class::InvalidArgument, exception_message.as_bytes())
    );
}

#[rstest]
#[case::data_set_0("foo", "scheme://localhost?with_value=foo", "with_value", None)]
#[case::data_set_1("", "scheme://localhost?empty=", "empty", None)]
#[case::data_set_2("0", "scheme://localhost?zero=0", "zero", None)]
#[case::data_set_3(
    "default-value",
    "scheme://localhost?option=value",
    "non_existent_property",
    Some("default-value")
)]
fn testGetOption(
    #[case] expected: &str,
    #[case] dsn_string: &str,
    #[case] option: &str,
    #[case] default: Option<&str>,
) {
    let dsn = Dsn::new(dsn_string).unwrap();
    assert_eq!(
        dsn.get_option(option, default.map_or(Value::Null, Value::from)),
        Value::from(expected)
    );
}

#[rstest]
#[case::data_set_0("value", "with_value=value", "with_value")]
#[case::data_set_1("0", "timeout=0", "timeout")]
fn testGetRequiredOption(
    #[case] expected_value: &str,
    #[case] options: &str,
    #[case] option: &str,
) {
    let dsn = Dsn::new(format!("scheme://localhost?{options}")).unwrap();
    assert_eq!(
        dsn.get_required_option(option).unwrap(),
        Value::from(expected_value)
    );
}

#[rstest]
#[case::data_set_0(
    "The option \"foo_bar\" is required but missing.",
    "with_value=value",
    "foo_bar"
)]
#[case::data_set_1(
    "The option \"with_empty_string\" is required but missing.",
    "with_empty_string=",
    "with_empty_string"
)]
fn testGetRequiredOptionThrowsMissingRequiredOptionException(
    #[case] expected_exception_message: &str,
    #[case] options: &str,
    #[case] option: &str,
) {
    let dsn = Dsn::new(format!("scheme://localhost?{options}")).unwrap();
    let error = dsn.get_required_option(option).unwrap_err();
    assert_eq!(
        (error.class(), error.get_message()),
        (
            &Class::MissingRequiredOption,
            expected_exception_message.as_bytes()
        )
    );
}
