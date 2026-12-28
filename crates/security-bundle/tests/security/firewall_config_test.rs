//! Port of `Tests/Security/FirewallConfigTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Security/FirewallConfigTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_security_bundle::security::{FirewallConfig, FirewallConfigOptions};

#[test]
fn testGetters() {
    let authenticators = vec!["form_login".to_owned(), "remember_me".to_owned()];
    let switch_user = php_array![
        "provider" => Value::Null,
        "parameter" => "_switch_user",
        "role" => "ROLE_ALLOWED_TO_SWITCH",
    ];

    let config = FirewallConfig::new(
        "foo_firewall",
        "foo_user_checker",
        FirewallConfigOptions {
            request_matcher: Some("foo_request_matcher".to_owned()),
            security_enabled: false,
            stateless: false,
            provider: Some("foo_provider".to_owned()),
            context: Some("foo_context".to_owned()),
            entry_point: Some("foo_entry_point".to_owned()),
            access_denied_handler: Some("foo_access_denied_handler".to_owned()),
            access_denied_url: Some("foo_access_denied_url".to_owned()),
            authenticators: authenticators.clone(),
            switch_user: Some(switch_user.clone()),
            logout: None,
        },
    );

    assert_eq!("foo_firewall", config.get_name());
    assert_eq!(Some("foo_request_matcher"), config.get_request_matcher());
    assert!(!config.is_security_enabled());
    assert!(!config.is_stateless());
    assert_eq!(Some("foo_provider"), config.get_provider());
    assert_eq!(Some("foo_context"), config.get_context());
    assert_eq!(Some("foo_entry_point"), config.get_entry_point());
    assert_eq!(
        Some("foo_access_denied_handler"),
        config.get_access_denied_handler()
    );
    assert_eq!(
        Some("foo_access_denied_url"),
        config.get_access_denied_url()
    );
    assert_eq!("foo_user_checker", config.get_user_checker());
    assert_eq!(authenticators.as_slice(), config.get_authenticators());
    assert_eq!(Some(&switch_user), config.get_switch_user());
}
