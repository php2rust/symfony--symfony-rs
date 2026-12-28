//! Upstream: symfony/mailer Tests/Transport/DsnTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailer::transport::Dsn;
use rstest::rstest;

fn dsn(
    scheme: &str,
    host: &str,
    user: Option<&str>,
    password: Option<&str>,
    port: Option<i64>,
) -> Dsn {
    Dsn::new(
        scheme,
        host,
        user.map(str::to_owned),
        password.map(str::to_owned),
        port,
        PhpArray::new(),
    )
}

#[rstest]
#[case::simple_smtp_without_user_and_pass(
    "smtp://example.com",
    dsn("smtp", "example.com", None, None, None)
)]
#[case::simple_dsn_including_at_sign_but_no_user_password_token(
    "scheme://@localhost",
    dsn("scheme", "localhost", None, None, None)
)]
#[case::simple_dsn_including_colon_and_at_sign_but_no_user_password_token(
    "scheme://:@localhost",
    dsn("scheme", "localhost", None, None, None)
)]
#[case::simple_dsn_including_user_colon_and_at_sign_but_no_password(
    "scheme://user1:@localhost",
    dsn("scheme", "localhost", Some("user1"), None, None)
)]
#[case::simple_dsn_including_colon_password_and_at_sign_but_no_user(
    "scheme://:pass@localhost",
    dsn("scheme", "localhost", None, Some("pass"), None)
)]
#[case::simple_smtp_with_custom_port(
    "smtp://user1:pass2@example.com:99",
    dsn("smtp", "example.com", Some("user1"), Some("pass2"), Some(99))
)]
#[case::gmail_smtp_with_urlencoded_user_and_pass(
    "smtp://u%24er:pa%24s@gmail",
    dsn("smtp", "gmail", Some("u$er"), Some("pa$s"), None)
)]
#[case::mailgun_api_with_custom_options(
    "api://u%24er:pa%24s@mailgun?region=eu",
    Dsn::new(
        "api",
        "mailgun",
        Some("u$er".to_owned()),
        Some("pa$s".to_owned()),
        None,
        PhpArray::from_iter([("region", Value::from("eu"))]),
    )
)]
fn testFromString(#[case] string: &str, #[case] dsn: Dsn) {
    assert_eq!(dsn, Dsn::from_string(string).expect("a valid DSN"));
}

#[test]
fn testGetOption() {
    let options = PhpArray::from_iter([
        ("with_value", Value::from("some value")),
        ("nullable", Value::Null),
    ]);
    let dsn = Dsn::new("smtp", "example.com", None, None, None, options);

    assert!(Value::from("some value").identical(&dsn.get_option("with_value", Value::Null)));
    assert!(Value::from("default").identical(&dsn.get_option("nullable", Value::from("default"))));
    assert!(
        Value::from("default")
            .identical(&dsn.get_option("not_existent_property", Value::from("default")))
    );
}

#[rstest]
#[case::no_host("some://", "The mailer DSN is invalid.")]
#[case::no_scheme("//sendmail", "The mailer DSN must contain a scheme.")]
#[case::file(
    "file:///some/path",
    "The mailer DSN must contain a host (use \"default\" by default)."
)]
fn testInvalidDsn(#[case] dsn: &str, #[case] exception_message: &str) {
    let error = Dsn::from_string(dsn).expect_err("an invalid DSN");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(exception_message, error.message());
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
    let dsn = Dsn::from_string(dsn_string).expect("a valid DSN");
    assert_eq!(expected, dsn.get_boolean_option(option, default));
}

#[rstest]
#[case::typo("scheme://localhost?enabled=ture", "ture")]
#[case::enabled("scheme://localhost?enabled=enabled", "enabled")]
#[case::two("scheme://localhost?enabled=2", "2")]
#[case::array("scheme://localhost?enabled[]=1", "array")]
fn testGetBooleanOptionWithANonBooleanValue(#[case] dsn_string: &str, #[case] value: &str) {
    let dsn = Dsn::from_string(dsn_string).expect("a valid DSN");

    let (option, deprecations) =
        symfony_deprecation_contracts::collect(|| dsn.get_boolean_option("enabled", false));

    assert!(!option);
    assert_eq!(
        vec![format!(
            "Since symfony/mailer 8.2: Value \"{value}\" of the \"enabled\" DSN option is not a boolean; reading it as false is deprecated and will throw in 9.0."
        )],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
}
