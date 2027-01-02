//! Port of ConfigurationTest.php.
//!
//! Upstream: symfony/rate-limiter Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_rate_limiter_dependency_injection::RateLimiterBundle;
use rstest::rstest;
use symfony_bundle_test::{assert_invalid_configuration, process as process_configs};
use symfony_dependency_injection::bundle_support::config::{array, at, get, key};

fn process(config: PhpArray) -> PhpArray {
    process_configs(RateLimiterBundle, "rate_limiter", vec![config.into()]).unwrap()
}

#[track_caller]
fn assert_invalid(message: &str, config: PhpArray) {
    let processed = process_configs(RateLimiterBundle, "rate_limiter", vec![config.into()]);
    assert_invalid_configuration(message, processed);
}

/// `array_keys($config['limiters'])`.
fn limiters(config: &PhpArray) -> Vec<String> {
    array(config, "limiters").keys().map(key).collect()
}

#[test]
fn testDefaultConfig() {
    let config = process(PhpArray::new());
    let expected = php_array![
        "limiters" => PhpArray::new(),
        "enabled" => true,
        "builder" => php_array![
            "lock_factory" => "auto",
            "cache_pool" => "cache.rate_limiter",
            "storage_service" => Value::Null,
        ],
    ];
    assert_eq!(expected, config);
    assert!(expected.keys().eq(config.keys()));
}

#[test]
fn testLimitersCanBeDeclaredWithoutTheLimitersKey() {
    let config = process(php_array![
        "foo" => php_array!["policy" => "fixed_window", "limit" => 5, "interval" => "1 minute"],
    ]);

    assert_eq!(vec!["foo"], limiters(&config));
    assert_eq!(&Value::Bool(true), get(&config, "enabled"));
}

#[test]
fn testTheBuilderIsNotReadAsALimiterName() {
    // no "limiters" key: the shorthand would otherwise read "builder" as a limiter name
    let config = process(php_array!["builder" => php_array!["cache_pool" => "my.pool"]]);

    assert_eq!(Vec::<String>::new(), limiters(&config));
    assert_eq!(
        &Value::from("my.pool"),
        at(get(&config, "builder"), "cache_pool")
    );
}

#[test]
fn testTheEnabledKeyIsNotReadAsALimiterName() {
    let config = process(php_array![
        "enabled" => false,
        "foo" => php_array!["policy" => "no_limit"],
    ]);

    assert_eq!(&Value::Bool(false), get(&config, "enabled"));
    assert_eq!(vec!["foo"], limiters(&config));
}

#[test]
fn testTheBuilderCanBeConfiguredAlongsideLimiters() {
    let foo = php_array!["policy" => "fixed_window", "limit" => 5, "interval" => "1 minute"];
    let config = process(php_array![
        "limiters" => php_array!["foo" => foo],
        "builder" => php_array!["cache_pool" => "my.pool"],
    ]);

    assert_eq!(vec!["foo"], limiters(&config));
    assert_eq!(
        &Value::from("my.pool"),
        at(get(&config, "builder"), "cache_pool")
    );
}

#[test]
fn testALimitIsRequired() {
    assert_invalid(
        "A limit must be provided when using a policy different than \"compound\" or \"no_limit\".",
        php_array!["foo" => php_array!["policy" => "fixed_window", "interval" => "1 minute"]],
    );
}

const INTERVAL_REQUIRED: &str = "An \"interval\" must be provided when using the \"fixed_window\" or \"sliding_window\" policy.";
const RATE_REQUIRED: &str =
    "A \"rate\" with an \"interval\" must be provided when using the \"token_bucket\" policy.";

/// `provideIncompleteRateLimiters()`.
#[rstest]
#[case::fixed_window(
    php_array!["policy" => "fixed_window", "limit" => 5],
    INTERVAL_REQUIRED
)]
#[case::sliding_window(
    php_array!["policy" => "sliding_window", "limit" => 5],
    INTERVAL_REQUIRED
)]
#[case::token_bucket(
    php_array!["policy" => "token_bucket", "limit" => 5],
    RATE_REQUIRED
)]
#[case::token_bucket_with_a_misplaced_interval(
    php_array!["policy" => "token_bucket", "limit" => 5, "interval" => "1 minute"],
    RATE_REQUIRED
)]
#[case::token_bucket_with_a_rate_without_interval(
    php_array!["policy" => "token_bucket", "limit" => 5, "rate" => php_array!["amount" => 5]],
    RATE_REQUIRED
)]
fn testAnIntervalIsRequired(#[case] limiter: PhpArray, #[case] message: &str) {
    assert_invalid(message, php_array!["login" => limiter]);
}

#[test]
fn testAnchorAtRequiresTheFixedWindowPolicy() {
    assert_invalid(
        "The \"anchor_at\" option is only supported with the \"fixed_window\" policy.",
        php_array!["foo" => php_array![
            "policy" => "sliding_window",
            "limit" => 5,
            "interval" => "1 month",
            "anchor_at" => "2024-01-05 00:00:00 UTC",
        ]],
    );
}

#[test]
fn testAnchorAtRequiresAMonthlyOrYearlyInterval() {
    assert_invalid(
        "The \"anchor_at\" option requires an \"interval\" of at least one month.",
        php_array!["foo" => php_array![
            "policy" => "fixed_window",
            "limit" => 5,
            "interval" => "1 hour",
            "anchor_at" => "2024-01-05 00:00:00 UTC",
        ]],
    );
}

#[test]
fn testLimiterNamesWithDashesAreNotNormalized() {
    let limiter = php_array!["my-limiter" => php_array!["policy" => "no_limit"]];
    assert_eq!(vec!["my-limiter"], limiters(&process(limiter.clone())));
    assert_eq!(
        vec!["my-limiter"],
        limiters(&process(php_array!["limiters" => limiter]))
    );
}

#[test]
fn testCompoundLimiterNamesWithDashesAreNotNormalized() {
    let sub_limiters = php_array!["my-limiter" => PhpArray::new()];
    let config = process(php_array!["limiters" => php_array![
        "my-limiter" => php_array!["policy" => "no_limit"],
        "compound" => php_array!["policy" => "compound", "limiters" => sub_limiters],
    ]]);

    let compound = at(get(&config, "limiters"), "compound");
    let sub_limiters = compound.as_array().map(|c| array(c, "limiters")).unwrap();
    assert_eq!(
        vec![&Key::from("my-limiter")],
        sub_limiters.keys().collect::<Vec<_>>()
    );
}
