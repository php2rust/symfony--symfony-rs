//! LocoProviderFactoryWithoutTranslatorBagTest.php: the factory tests of
//! `LocoProviderFactoryTest`, with no translator bag.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderFactoryWithoutTranslatorBagTest.php

use rstest::rstest;

use crate::loco_provider_factory_test::{
    Case, create, incomplete_dsn, supports, unsupported_scheme,
};

const CASE: Case = Case { with_bag: false };

#[rstest]
#[case::d0(true, "loco://API_KEY@default")]
#[case::d1(false, "somethingElse://API_KEY@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    supports(&CASE, expected, dsn);
}

#[rstest]
#[case::d0("loco://localise.biz", "loco://API_KEY@default")]
#[case::d1(
    "loco://localise.biz?status=translated,provisional",
    "loco://API_KEY@default?status=translated,provisional"
)]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    create(&CASE, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://API_KEY@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    unsupported_scheme(&CASE, dsn);
}

#[rstest]
#[case::d0("loco://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    incomplete_dsn(&CASE, dsn);
}
