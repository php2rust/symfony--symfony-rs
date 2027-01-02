//! Port of `Tests/ParameterBagUtilsTest.php`.
//!
//! Upstream: symfony/security-http Tests/ParameterBagUtilsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::parameter_bag_utils::{
    get_bag_value, get_request_parameter_value,
};
use rstest::rstest;
use symfony_http_foundation::parameter_bag::ParameterBag;

use crate::common::post_request;

#[rstest]
#[case::nested_value(php_array!["login" => php_array!["username" => "foo"]], "login[username]", &Value::from("foo"))]
#[case::missing_key(php_array!["login" => php_array!["username" => "foo"]], "login[password]", &Value::Null)]
#[case::missing_root(PhpArray::new(), "login[username]", &Value::Null)]
#[case::scalar_root(php_array!["login" => "foo"], "login[username]", &Value::Null)]
#[case::scalar_root_and_deeper_path(php_array!["login" => "foo"], "login[a][b]", &Value::Null)]
#[case::scalar_leaf_and_deeper_path(php_array!["login" => php_array!["username" => "foo"]], "login[username][0]", &Value::Null)]
#[case::null_leaf_and_deeper_path(php_array!["login" => php_array!["username" => Value::Null]], "login[username][0]", &Value::Null)]
fn testGetParameterBagValue(
    #[case] parameters: PhpArray,
    #[case] path: &str,
    #[case] expected: &Value,
) {
    assert_eq!(
        *expected,
        get_bag_value(&ParameterBag::new(parameters), path).unwrap()
    );
}

#[rstest]
#[case::nested_value(php_array!["login" => php_array!["username" => "foo"]], "login[username]", &Value::from("foo"))]
#[case::missing_key(php_array!["login" => php_array!["username" => "foo"]], "login[password]", &Value::Null)]
#[case::missing_root(PhpArray::new(), "login[username]", &Value::Null)]
#[case::scalar_root(php_array!["login" => "foo"], "login[username]", &Value::Null)]
#[case::scalar_root_and_deeper_path(php_array!["login" => "foo"], "login[a][b]", &Value::Null)]
#[case::scalar_leaf_and_deeper_path(php_array!["login" => php_array!["username" => "foo"]], "login[username][0]", &Value::Null)]
#[case::null_leaf_and_deeper_path(php_array!["login" => php_array!["username" => Value::Null]], "login[username][0]", &Value::Null)]
fn testGetRequestParameterValue(
    #[case] parameters: PhpArray,
    #[case] path: &str,
    #[case] expected: &Value,
) {
    let value = post_request("/", parameters)
        .with_mut(|r| get_request_parameter_value(r, path, &PhpArray::new()));

    assert_eq!(*expected, value.unwrap());
}

#[test]
fn testGetRequestParameterValueFallsBackOnTheRequestWhenTheGivenParametersAreScalar() {
    let request = post_request("/", php_array!["remember" => php_array!["me" => "1"]]);

    let value = request.with_mut(|r| {
        get_request_parameter_value(r, "remember[me]", &php_array!["remember" => "on"])
    });

    assert_eq!(Value::from("1"), value.unwrap());
}
