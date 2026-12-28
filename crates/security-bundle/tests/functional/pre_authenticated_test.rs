//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\PreAuthenticatedTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/PreAuthenticatedTest.json`; the cookies' values
//! aside).
//!
//! Upstream: symfony/security-bundle Tests/Functional/PreAuthenticatedTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_kernel::program;

use super::app::with_test_case;
use super::remember_me_bundle;
use super::scenario::{Step, assert_recorded, run};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\PreAuthenticatedTest";

#[rstest]
#[case::x509("#0", "/x509/profile", "SSL_CLIENT_S_DN_CN")]
#[case::x509_lazy("#1", "/x509_lazy/profile", "SSL_CLIENT_S_DN_CN")]
#[case::remote_user("#2", "/remote_user/profile", "REMOTE_USER")]
#[case::remote_user_lazy("#3", "/remote_user_lazy/profile", "REMOTE_USER")]
fn testSessionAloneDoesNotAuthenticate(
    #[case] data_set: &str,
    #[case] path: &'static str,
    #[case] credential: &str,
) {
    program::declare(remember_me_bundle::program());
    let name = format!("testSessionAloneDoesNotAuthenticate {data_set}");
    with_test_case(CLASS, &name, |case| {
        let credentials = php_array![credential => Value::from("alice")];
        let outcomes = run(
            case,
            "PreAuthenticated",
            "config.yml",
            vec![
                Step::Request("GET", path, PhpArray::new(), credentials),
                Step::Request("GET", path, PhpArray::new(), PhpArray::new()),
            ],
        );
        assert_eq!("alice", outcomes[0].content());
        assert_eq!(401, outcomes[1].status());
        assert_recorded(CLASS, &name, &outcomes);
    });
}
