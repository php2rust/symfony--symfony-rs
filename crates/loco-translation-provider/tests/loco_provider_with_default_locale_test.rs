//! LocoProviderWithDefaultLocaleTest.php: `LocoProviderTest`'s tests with
//! the deprecated constructor, which has a `$defaultLocale`.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderWithDefaultLocaleTest.php

use std::sync::Arc;

use php2rs_rustfony_loco_translation_provider::LocoProvider;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_translation::loader::ArrayLoader;
use symfony_translation::provider::ProviderInterface;

use crate::loco_provider_test::{
    Form, complete_write_process, delete_process, delete_server_error,
    read_does_not_load_local_files, read_for_all_domains, read_for_locale_that_does_not_exist,
    read_for_many_locales_and_many_domains, read_for_no_locales,
    read_for_one_locale_and_one_domain, read_with_domain_mapping,
    read_with_domains_and_filters_mixed, read_with_last_modified, read_with_restrict_to_status,
    to_string, write_create_locale_server_error, write_does_not_create_locales_loco_already_has,
    write_import_server_error,
};

#[rstest]
fn testTrailingArgumentsCanBeOmitted() {
    let (provider, deprecations) = symfony_deprecation_contracts::collect(|| {
        LocoProvider::with_default_locale(
            Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
            Arc::new(ArrayLoader),
            Arc::new(NullLogger),
            "en",
            "localise.biz/api/",
            None,
            None,
            None,
        )
    });

    assert_eq!(deprecations.len(), 1);
    assert_eq!(
        String::from_utf8_lossy(&deprecations[0].message),
        "Since symfony/loco-translation-provider 8.2: \"Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProvider\" constructor \"$defaultLocale\" parameter has no effect and will be removed in version 9.0."
    );
    assert_eq!(
        provider.to_php_string().as_bytes(),
        b"loco://localise.biz/api/"
    );
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testToString(#[case] row: usize) {
    to_string(Form::DefaultLocale, row);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    read_for_one_locale_and_one_domain(Form::DefaultLocale, row);
}

#[rstest]
#[case::d0(&[])]
#[case::d1(&["*"])]
fn testReadForAllDomains(#[case] domains: &[&'static str]) {
    read_for_all_domains(Form::DefaultLocale, domains);
}

#[rstest]
fn testCompleteWriteProcess() {
    complete_write_process(Form::DefaultLocale);
}

#[rstest]
fn testWriteDoesNotCreateLocalesLocoAlreadyHas() {
    write_does_not_create_locales_loco_already_has(Form::DefaultLocale);
}

#[rstest]
fn testWriteCreateLocaleServerError() {
    write_create_locale_server_error(Form::DefaultLocale);
}

#[rstest]
fn testWriteImportServerError() {
    write_import_server_error(Form::DefaultLocale);
}

#[rstest]
fn testReadForManyLocalesAndManyDomains() {
    read_for_many_locales_and_many_domains(Form::DefaultLocale);
}

#[rstest]
fn testReadForNoLocales() {
    read_for_no_locales(Form::DefaultLocale);
}

#[rstest]
fn testReadWithLastModified() {
    read_with_last_modified(Form::DefaultLocale);
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    read_does_not_load_local_files(Form::DefaultLocale);
}

#[rstest]
fn testDeleteProcess() {
    delete_process(Form::DefaultLocale);
}

#[rstest]
fn testDeleteServerError() {
    delete_server_error(Form::DefaultLocale);
}

#[rstest]
fn testReadWithRestrictToStatus() {
    read_with_restrict_to_status(Form::DefaultLocale);
}

#[rstest]
fn testReadWithDomainMapping() {
    read_with_domain_mapping(Form::DefaultLocale);
}

#[rstest]
fn testReadWithDomainsAndFiltersMixed() {
    read_with_domains_and_filters_mixed(Form::DefaultLocale);
}

#[rstest]
fn testReadForLocaleThatDoesNotExistWarnsOnceAndReturnsAnEmptyBag() {
    read_for_locale_that_does_not_exist(Form::DefaultLocale);
}
