//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\MissingUserProviderTest.php.
//!
//! Upstream: symfony/security-bundle Tests/Functional/MissingUserProviderTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_browser_kit::error::Error;

use super::app::{data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\MissingUserProviderTest";

/// The request's error: its class and message, from the outermost one.
fn request_error() -> Option<Vec<(String, String)>> {
    with_test_case(CLASS, "testUserProviderIsNeeded", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "MissingUserProvider", "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(|browser| {
            let error = browser
                .request(
                    "GET",
                    "/",
                    RequestOptions {
                        server: php_array![
                            "PHP_AUTH_USER" => "username",
                            "PHP_AUTH_PW" => "pa$$word",
                        ],
                        ..RequestOptions::default()
                    },
                )
                .expect_err("the request throws");
            let mut chain = Vec::new();
            match error {
                Error::Thrown(thrown) => {
                    let mut thrown = Some(&thrown);
                    while let Some(t) = thrown {
                        chain.push((t.class.clone(), t.message.to_string_lossy().into_owned()));
                        thrown = t.previous.as_deref();
                    }
                }
                other => chain.push((other.class().to_owned(), other.to_string())),
            }
            chain
        })
    })
}

#[test]
fn testUserProviderIsNeeded() {
    let Some(chain) = request_error() else {
        return;
    };
    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        chain[0].0
    );
    assert!(
        chain[0]
            .1
            .contains("\"default\" firewall requires a user provider but none was defined"),
        "{chain:?}"
    );
}

#[test]
fn the_error_is_php_s() {
    let Some(chain) = request_error() else {
        return;
    };
    let recorded = &data(CLASS).expect("recorded")["kernels"]["config.yml"]["requests"][0][2];
    let recorded: Vec<(String, String)> = recorded
        .as_array()
        .expect("an exception chain")
        .iter()
        .map(|e| {
            (
                e[0].as_str().expect("a class").to_owned(),
                e[1].as_str().expect("a message").to_owned(),
            )
        })
        .collect();
    assert_eq!(recorded, chain);
}
