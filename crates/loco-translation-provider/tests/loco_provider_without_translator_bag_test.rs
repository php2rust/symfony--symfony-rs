//! LocoProviderWithoutTranslatorBagTest.php: `LocoProviderTest`'s tests with
//! a provider that has no translator bag, and its own
//! testReadWithLastModified (no `If-Modified-Since` is sent, so both reads
//! load every response).
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderWithoutTranslatorBagTest.php

use std::sync::Arc;

use rstest::rstest;
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::test::ProviderTestCase;

use crate::loco_provider_test::{
    Form, ManyRow, assert_catalogues, client, complete_write_process, create_provider,
    delete_process, delete_server_error, last_modified, last_modified_responses,
    read_does_not_load_local_files, read_for_all_domains, read_for_locale_that_does_not_exist,
    read_for_many_locales_and_many_domains, read_for_no_locales,
    read_for_one_locale_and_one_domain, read_with_domain_mapping,
    read_with_domains_and_filters_mixed, read_with_restrict_to_status,
    responses_for_read_with_last_modified, to_string, write_create_locale_server_error,
    write_does_not_create_locales_loco_already_has, write_import_server_error,
};

#[rstest]
fn testReadWithLastModified() {
    let row = Arc::new(responses_for_read_with_last_modified());
    let responses = last_modified_responses(&row, 200, |_, headers| {
        assert_eq!(headers, ["Accept: */*"]);
    });
    let count = responses.len();

    let loader = ManyRow::loader(&row);
    let mut case = ProviderTestCase {
        loader: Some(Arc::clone(&loader) as Arc<dyn LoaderInterface>),
        ..ProviderTestCase::default()
    };

    let provider = create_provider(
        Form::WithoutBag,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    );

    let translator_bag = provider.read(&row.domains(), &row.locales()).unwrap();

    assert_catalogues(&row.expected, &translator_bag);

    let responses = last_modified_responses(&row, 200, |locale, headers| {
        let if_modified_since = format!("If-Modified-Since: {}", last_modified(locale));
        assert!(!headers.contains(&if_modified_since));
        assert_eq!(headers, ["Accept: */*"]);
    });

    let provider = create_provider(
        Form::WithoutBag,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    );

    let translator_bag = provider.read(&row.domains(), &row.locales()).unwrap();

    assert_catalogues(&row.expected, &translator_bag);
    assert_eq!(loader.calls(), count * 2);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testToString(#[case] row: usize) {
    to_string(Form::WithoutBag, row);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    read_for_one_locale_and_one_domain(Form::WithoutBag, row);
}

#[rstest]
#[case::d0(&[])]
#[case::d1(&["*"])]
fn testReadForAllDomains(#[case] domains: &[&'static str]) {
    read_for_all_domains(Form::WithoutBag, domains);
}

#[rstest]
fn testCompleteWriteProcess() {
    complete_write_process(Form::WithoutBag);
}

#[rstest]
fn testWriteDoesNotCreateLocalesLocoAlreadyHas() {
    write_does_not_create_locales_loco_already_has(Form::WithoutBag);
}

#[rstest]
fn testWriteCreateLocaleServerError() {
    write_create_locale_server_error(Form::WithoutBag);
}

#[rstest]
fn testWriteImportServerError() {
    write_import_server_error(Form::WithoutBag);
}

#[rstest]
fn testReadForManyLocalesAndManyDomains() {
    read_for_many_locales_and_many_domains(Form::WithoutBag);
}

#[rstest]
fn testReadForNoLocales() {
    read_for_no_locales(Form::WithoutBag);
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    read_does_not_load_local_files(Form::WithoutBag);
}

#[rstest]
fn testDeleteProcess() {
    delete_process(Form::WithoutBag);
}

#[rstest]
fn testDeleteServerError() {
    delete_server_error(Form::WithoutBag);
}

#[rstest]
fn testReadWithRestrictToStatus() {
    read_with_restrict_to_status(Form::WithoutBag);
}

#[rstest]
fn testReadWithDomainMapping() {
    read_with_domain_mapping(Form::WithoutBag);
}

#[rstest]
fn testReadWithDomainsAndFiltersMixed() {
    read_with_domains_and_filters_mixed(Form::WithoutBag);
}

#[rstest]
fn testReadForLocaleThatDoesNotExistWarnsOnceAndReturnsAnEmptyBag() {
    read_for_locale_that_does_not_exist(Form::WithoutBag);
}
