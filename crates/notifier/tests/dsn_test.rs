//! Upstream: symfony/notifier Tests/Transport/DsnTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_notifier::transport::Dsn;
use rstest::rstest;

fn options(pairs: &[(&str, &str)]) -> PhpArray {
    PhpArray::from_iter(pairs.iter().map(|(k, v)| (*k, Value::from(*v))))
}

#[rstest]
#[case::simple_dsn("scheme://localhost",  ("scheme", "localhost"), None, None, None, &[], None)]
#[case::simple_dsn_including_at_sign_but_no_user_password_token("scheme://@localhost",  ("scheme", "localhost"), None, None, None, &[], None)]
#[case::simple_dsn_including_colon_and_at_sign_but_no_user_password_token("scheme://:@localhost",  ("scheme", "localhost"), None, None, None, &[], None)]
#[case::simple_dsn_including_user_colon_and_at_sign_but_no_password("scheme://user1:@localhost",  ("scheme", "localhost"), Some("user1"), None, None, &[], None)]
#[case::simple_dsn_including_colon_password_and_at_sign_but_no_user("scheme://:pass@localhost",  ("scheme", "localhost"), None, Some("pass"), None, &[], None)]
#[case::dsn_with_user_and_pass("scheme://u$er:pa$s@localhost",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), None, &[], None)]
#[case::dsn_with_user_and_pass_and_custom_port("scheme://u$er:pa$s@localhost:8000",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), Some(8000), &[], None)]
#[case::dsn_with_user_and_pass_custom_port_and_custom_path("scheme://u$er:pa$s@localhost:8000/channel",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), Some(8000), &[], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_option("scheme://u$er:pa$s@localhost:8000/channel?from=FROM",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), Some(8000), &[("from", "FROM")], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_options("scheme://u$er:pa$s@localhost:8000/channel?from=FROM&to=TO",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), Some(8000), &[("from", "FROM"), ("to", "TO")], Some("/channel"))]
#[case::dsn_with_user_and_pass_custom_port_custom_path_and_custom_options_and_custom_options_keep_the_same_order("scheme://u$er:pa$s@localhost:8000/channel?to=TO&from=FROM",  ("scheme", "localhost"), Some("u$er"), Some("pa$s"), Some(8000), &[("to", "TO"), ("from", "FROM")], Some("/channel"))]
fn testConstruct(
    #[case] dsn_string: &str,
    #[case] (scheme, host): (&str, &str),
    #[case] user: Option<&str>,
    #[case] password: Option<&str>,
    #[case] port: Option<i64>,
    #[case] expected_options: &[(&str, &str)],
    #[case] path: Option<&str>,
) {
    let dsn = Dsn::new(dsn_string).expect("a valid DSN");
    assert_eq!(dsn_string, dsn.get_original_dsn());

    assert_eq!(scheme, dsn.get_scheme());
    assert_eq!(host, dsn.get_host());
    assert_eq!(user, dsn.get_user());
    assert_eq!(password, dsn.get_password());
    assert_eq!(port, dsn.get_port(None));
    assert_eq!(path, dsn.get_path());
    assert!(
        Value::from(options(expected_options)).identical(&Value::from(dsn.get_options().clone()))
    );
}

#[rstest]
#[case::no_host("some://", "The notifier DSN is invalid.")]
#[case::no_scheme("//slack", "The notifier DSN must contain a scheme.")]
#[case::file(
    "file:///some/path",
    "The notifier DSN must contain a host (use \"default\" by default)."
)]
fn testInvalidDsn(#[case] dsn_string: &str, #[case] exception_message: &str) {
    let error = Dsn::new(dsn_string).expect_err("InvalidArgumentException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(exception_message, error.message());
}

#[rstest]
#[case::with_value(
    Value::from("foo"),
    "scheme://localhost?with_value=foo",
    "with_value",
    None
)]
#[case::empty(Value::from(""), "scheme://localhost?empty=", "empty", None)]
#[case::zero(Value::from("0"), "scheme://localhost?zero=0", "zero", None)]
#[case::default(
    Value::from("default-value"),
    "scheme://localhost?option=value",
    "non_existent_property",
    Some("default-value")
)]
fn testGetOption(
    #[case] expected: Value,
    #[case] dsn_string: &str,
    #[case] option: &str,
    #[case] default: Option<&str>,
) {
    let dsn = Dsn::new(dsn_string).expect("a valid DSN");

    assert!(expected.identical(&dsn.get_option(option, default.map_or(Value::Null, Value::from))));
}

#[rstest]
#[case::with_value("value", "with_value=value", "with_value")]
#[case::zero("0", "timeout=0", "timeout")]
fn testGetRequiredOption(
    #[case] expected_value: &str,
    #[case] options: &str,
    #[case] option: &str,
) {
    let dsn = Dsn::new(&format!("scheme://localhost?{options}")).expect("a valid DSN");

    assert!(
        Value::from(expected_value)
            .identical(&dsn.get_required_option(option).expect("the option"))
    );
}

#[rstest]
#[case::missing(
    "The option \"foo_bar\" is required but missing.",
    "with_value=value",
    "foo_bar"
)]
#[case::empty_string(
    "The option \"with_empty_string\" is required but missing.",
    "with_empty_string=",
    "with_empty_string"
)]
fn testGetRequiredOptionThrowsMissingRequiredOptionException(
    #[case] expected_exception_message: &str,
    #[case] options: &str,
    #[case] option: &str,
) {
    let dsn = Dsn::new(&format!("scheme://localhost?{options}")).expect("a valid DSN");

    let error = dsn
        .get_required_option(option)
        .expect_err("MissingRequiredOptionException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\MissingRequiredOptionException"));
    assert_eq!(expected_exception_message, error.message());
}

#[rstest]
#[case::one(true, "scheme://localhost?enabled=1", "enabled", false)]
#[case::true_(true, "scheme://localhost?enabled=true", "enabled", false)]
#[case::on(true, "scheme://localhost?enabled=on", "enabled", false)]
#[case::yes(true, "scheme://localhost?enabled=yes", "enabled", false)]
#[case::zero(false, "scheme://localhost?enabled=0", "enabled", false)]
#[case::false_(false, "scheme://localhost?enabled=false", "enabled", false)]
#[case::off(false, "scheme://localhost?enabled=off", "enabled", false)]
#[case::no(false, "scheme://localhost?enabled=no", "enabled", false)]
#[case::missing_default_false(false, "scheme://localhost", "not_existant", false)]
#[case::missing_default_true(true, "scheme://localhost", "not_existant", true)]
#[case::empty(false, "scheme://localhost?enabled=", "enabled", true)]
fn testGetBooleanOption(
    #[case] expected: bool,
    #[case] dsn_string: &str,
    #[case] option: &str,
    #[case] default: bool,
) {
    let dsn = Dsn::new(dsn_string).expect("a valid DSN");

    assert_eq!(expected, dsn.get_boolean_option(option, default));
}

#[rstest]
#[case::typo("scheme://localhost?enabled=ture", "ture")]
#[case::word("scheme://localhost?enabled=enabled", "enabled")]
#[case::number("scheme://localhost?enabled=2", "2")]
#[case::list("scheme://localhost?enabled[]=1", "array")]
fn testGetBooleanOptionWithANonBooleanValue(#[case] dsn_string: &str, #[case] value: &str) {
    let dsn = Dsn::new(dsn_string).expect("a valid DSN");

    let (boolean, deprecations) =
        symfony_deprecation_contracts::collect(|| dsn.get_boolean_option("enabled", false));

    assert!(!boolean);
    assert_eq!(
        vec![format!(
            "Since symfony/notifier 8.2: Value \"{value}\" of the \"enabled\" DSN option is not a boolean; reading it as false is deprecated and will throw in 9.0."
        )],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
}
