//! Port of Symfony\Bridge\Monolog\Tests\Processor\SwitchUserTokenProcessorTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/SwitchUserTokenProcessorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_monolog_bridge::processor::SwitchUserTokenProcessor;
use symfony_security_core::authentication::token::SwitchUserToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};

use crate::record_factory::create;
use crate::security::{role_names, user, username_password_token};

#[test]
fn testProcessor() {
    let original_token = username_password_token("original_user", "ROLE_SUPER_ADMIN");
    let switch_user_token = SwitchUserToken::new(
        user("user", "passsword", &["ROLE_USER"]),
        "provider",
        role_names(&["ROLE_USER"]),
        original_token,
        None,
    )
    .unwrap()
    .into_ref();
    let token_storage = Arc::new(TokenStorage::new());
    token_storage.set_token(Some(switch_user_token)).unwrap();

    let processor = SwitchUserTokenProcessor::new(token_storage);
    let record = processor.invoke(create()).unwrap();

    let expected = php_array![
        "impersonator_token" => php_array![
            "authenticated" => true,
            "roles" => php_array!["ROLE_SUPER_ADMIN"],
            "user_identifier" => "original_user",
        ],
    ];
    assert_eq!(expected, record.extra);
}
