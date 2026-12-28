//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Tests\Webhook\ScalewayTrustChainTest.php.
//!
//! In the `network` group: it does nothing where the host does not answer,
//! as upstream's.
//!
//! Upstream: symfony/scaleway-mailer Tests/Webhook/ScalewayTrustChainTest.php

use php2rs_compatibility_tools::value::PhpArray;
use rstest::rstest;
use symfony_http_client::{HttpClient, HttpClientInterface as _};

/// `@file_get_contents($url)`.
fn official(region: &str) -> Option<Vec<u8>> {
    let url = format!("https://messaging.s3.fr-par.scw.cloud/{region}/sns/sns-trust-chain.pem");
    let response = HttpClient::create(PhpArray::new(), 6, 50)
        .ok()?
        .request("GET", url.as_bytes(), PhpArray::new())
        .ok()?;
    Some(response.get_content(true).ok()?.as_bytes().to_vec())
}

#[rstest]
#[case::fr_par("fr-par")]
#[case::nl_ams("nl-ams")]
fn testTrustChainIsUpToDate(#[case] region: &str) {
    let Some(official) = official(region) else {
        eprintln!("skipped: Unable to fetch the official Scaleway trust chain.");
        return;
    };

    assert_eq!(
        String::from_utf8_lossy(&official),
        include_str!("../../resources/sns-trust-chain.pem"),
        "The bundled Scaleway CA trust chain is out of sync with the official one for the \"{region}\" region."
    );
}
