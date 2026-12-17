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
    ManyRow, assert_catalogues, client, complete_write_process, create_provider, delete_process,
    delete_server_error, last_modified, last_modified_responses, read_does_not_load_local_files,
    read_for_all_domains, read_for_many_locales_and_many_domains,
    read_for_one_locale_and_one_domain, read_with_restrict_to_status,
    responses_for_read_with_last_modified, to_string, write_create_asset_server_error,
    write_create_locale_server_error, write_create_tag_server_error,
    write_get_assets_ids_server_error, write_tag_assets_server_error,
    write_tag_assets_server_error_with_comma, write_translate_assets_server_error,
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
        false,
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
        false,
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
    to_string(false, row);
}

#[rstest]
fn testCompleteWriteProcess() {
    complete_write_process(false);
}

#[rstest]
fn testWriteCreateAssetServerError() {
    write_create_asset_server_error(false);
}

#[rstest]
fn testWriteCreateTagServerError() {
    write_create_tag_server_error(false);
}

#[rstest]
fn testWriteTagAssetsServerError() {
    write_tag_assets_server_error(false);
}

#[rstest]
fn testWriteTagAssetsServerErrorWithComma() {
    write_tag_assets_server_error_with_comma(false);
}

#[rstest]
fn testWriteCreateLocaleServerError() {
    write_create_locale_server_error(false);
}

#[rstest]
fn testWriteGetAssetsIdsServerError() {
    write_get_assets_ids_server_error(false);
}

#[rstest]
fn testWriteTranslateAssetsServerError() {
    write_translate_assets_server_error(false);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    read_for_one_locale_and_one_domain(false, row);
}

#[rstest]
fn testReadForManyLocalesAndManyDomains() {
    read_for_many_locales_and_many_domains(false);
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    read_does_not_load_local_files(false);
}

#[rstest]
fn testDeleteProcess() {
    delete_process(false);
}

#[rstest]
fn testDeleteServerError() {
    delete_server_error(false);
}

#[rstest]
fn testReadForAllDomains() {
    read_for_all_domains(false);
}

#[rstest]
fn testReadWithRestrictToStatus() {
    read_with_restrict_to_status(false);
}
