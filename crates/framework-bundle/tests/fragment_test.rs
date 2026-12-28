//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\FragmentTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Fragment`
//! test case (`functional_app`); `FragmentController` is in
//! `functional_fragment_controller`. `insulate()` runs the client's
//! requests in a new PHP process, which this port does not have: the
//! insulated data set runs as the other one. The responses are also
//! compared with PHP's (`data/functional/Fragment.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/FragmentTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;

use super::functional_app::{Case, data, with_test_case};
use super::functional_fragment_controller::fragment_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\FragmentTest";

/// `createClient(['test_case' => 'Fragment', 'root_config' =>
/// 'config.yml', 'debug' => true])`, then the request of `path`: the
/// status and content.
fn request(case: &Case, path: &str) -> (i64, String) {
    let client = case
        .create_client(
            &php_array!["test_case" => "Fragment", "root_config" => "config.yml", "debug" => true],
            &PhpArray::new(),
        )
        .expect("createClient");
    client.with_mut(|browser| {
        browser
            .request("GET", path, RequestOptions::default())
            .expect("request");
        browser.get_response().expect("getResponse").with(|r| {
            (
                r.get_status_code(),
                r.get_content()
                    .map_or_default(|c| c.to_string_lossy().into_owned()),
            )
        })
    })
}

/// PHP's response to `path`.
fn recorded(path: &str) -> &'static serde_json::Value {
    &data("Fragment").expect("recorded")["kernels"]["config.yml"]["responses"][path]
}

#[rstest]
#[case::not_insulated(false)]
#[case::insulated(true)]
fn testFragment(#[case] insulate: bool) {
    symfony_http_kernel::program::declare(fragment_controller_program());
    with_test_case(CLASS, "testFragment", |case| {
        let (status, content) = request(case, "/fragment_home");

        assert_eq!(
            "bar txt\n--\nhtml\n--\nes\n--\nfr", content,
            "insulate: {insulate}"
        );
        assert_eq!(recorded("/fragment_home")[0].as_i64(), Some(status));
        assert_eq!(
            recorded("/fragment_home")[1].as_str(),
            Some(content.as_str())
        );
    });
}

#[test]
fn testGenerateFragmentUri() {
    symfony_http_kernel::program::declare(fragment_controller_program());
    with_test_case(CLASS, "testGenerateFragmentUri", |case| {
        let (status, content) = request(case, "/fragment_uri");

        // `#/_fragment\?(?:_expiration=.+&)?_hash=.+&_path=...$#`.
        let path = "&_path=_format%3Dhtml%26_locale%3Den%26_controller%3DSymfony%255CBundle%255CFrameworkBundle%255CTests%255CFunctional%255CBundle%255CTestBundle%255CController%255CFragmentController%253A%253AindexAction";
        let query = content
            .find("/_fragment?")
            .map(|at| &content[at + "/_fragment?".len()..])
            .expect("/_fragment?");
        let query = query
            .find("_hash=")
            .filter(|&at| at == 0 || query.starts_with("_expiration="))
            .map(|at| &query[at + "_hash=".len()..])
            .expect("_hash=");
        assert!(query.ends_with(path), "{content}");
        assert!(query.len() > path.len(), "{content}");
        assert_eq!(recorded("/fragment_uri")[0].as_i64(), Some(status));
        assert_eq!(
            recorded("/fragment_uri")[1].as_str(),
            Some(content.as_str())
        );
    });
}
