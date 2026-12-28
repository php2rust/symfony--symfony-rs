//! Port of Symfony\Component\VarDumper\Tests\Caster\CurlCasterTest.php: a
//! `CurlHandle` of this crate dumped by var-dumper's `CurlCaster`. It is
//! here because symfony-var-dumper cannot depend on this crate.
//!
//! Upstream: symfony/var-dumper Tests/Caster/CurlCasterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_http_client::curl_handle::{CurlHandleObject, install_var_dumper_caster};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

#[test]
fn testCastCurl() {
    install_var_dumper_caster();
    let ch = Value::Object(Arc::new(
        CurlHandleObject::curl_init(Some("http://example.com/")).unwrap(),
    ));

    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(
            "CurlHandle {\n  url: \"http://example.com/\"\n  content_type: null\n  http_code: 0\n%A\n}",
        ),
        &ch,
        0,
        "",
    );
}
