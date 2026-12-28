//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Tests\Transport\MicrosoftGraphTransportFactoryTest.php.
//!
//! Upstream: symfony/microsoft-graph-mailer Tests/Transport/MicrosoftGraphTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_microsoft_graph_mailer::TokenManager;
use php2rs_rustfony_microsoft_graph_mailer::transport::{
    MicrosoftGraphApiTransport, MicrosoftGraphTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

/// `self::TENANT`.
const TENANT: &str = "t3nant";

struct MicrosoftGraphTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MicrosoftGraphTransportFactoryTest {
    /// `new MicrosoftGraphTransportFactory(null, new MockHttpClient(), new
    /// NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MicrosoftGraphTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// `new MicrosoftGraphApiTransport($graph, new TokenManager($graph,
/// $auth, self::TENANT, self::USER, self::PASSWORD, $mockClient), $noSave,
/// $mockClient, null, new NullLogger())`.
fn expected(graph: &str, auth: &str, no_save: bool) -> MicrosoftGraphApiTransport {
    let client = mock_client();
    MicrosoftGraphApiTransport::new(
        graph,
        Arc::new(TokenManager::new(
            graph,
            auth,
            TENANT,
            USER,
            PASSWORD,
            client.clone(),
        )),
        no_save,
        Some(client),
        None,
        Some(Arc::new(NullLogger)),
    )
    .expect("transport")
}

#[rstest]
#[case::default(dsn("microsoftgraph+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MicrosoftGraphTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::default(
    dsn("microsoftgraph+api", "default", Some(USER), Some(PASSWORD), None, &[("tenantId", TENANT)]),
    expected("graph.microsoft.com", "login.microsoftonline.com", false)
)]
#[case::other(
    dsn("microsoftgraph+api", "other.ms.com", Some(USER), Some(PASSWORD), None, &[("tenantId", TENANT), ("authEndpoint", "auth.ms.com")]),
    expected("other.ms.com", "auth.ms.com", false)
)]
#[case::no_save(
    dsn("microsoftgraph+api", "default", Some(USER), Some(PASSWORD), None, &[("tenantId", TENANT), ("noSave", "1")]),
    expected("graph.microsoft.com", "login.microsoftonline.com", true)
)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: MicrosoftGraphApiTransport) {
    let transport = MicrosoftGraphTransportFactoryTest
        .create::<MicrosoftGraphApiTransport>(&dsn)
        .expect("a transport")
        .expect("a MicrosoftGraphApiTransport");
    assert_eq!(expected, *transport);
}

#[rstest]
#[case::foo(
    dsn("microsoft+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"microsoft+foo\" scheme is not supported; supported schemes for mailer \"microsoft graph api\" are: \"microsoftgraph+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MicrosoftGraphTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::nothing(dsn("microsoftgraph+api", "default", None, None, None, &[]))]
#[case::user(dsn("microsoftgraph+api", "default", Some(USER), None, None, &[]))]
#[case::password(dsn("microsoftgraph+api", "default", None, Some(PASSWORD), None, &[]))]
#[case::no_tenant(dsn("microsoftgraph+api", "default", Some(USER), Some(PASSWORD), None, &[]))]
#[case::no_auth_endpoint(dsn("microsoftgraph+api", "non-default", Some(USER), Some(PASSWORD), None, &[("tenantId", TENANT)]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MicrosoftGraphTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::http_graph("http://graph", "auth", "Graph")]
#[case::https_graph("https://graph", "auth", "Graph")]
#[case::http_auth("graph", "http://auth", "Auth")]
#[case::https_auth("graph", "https://auth", "Auth")]
fn testValidatesHttpNotProvided(
    #[case] graph: &str,
    #[case] auth: &str,
    #[case] failing_type: &str,
) {
    let factory = MicrosoftGraphTransportFactoryTest.get_factory();
    let dsn = dsn(
        "microsoftgraph+api",
        graph,
        Some(USER),
        Some(PASSWORD),
        None,
        &[("tenantId", TENANT), ("authEndpoint", auth)],
    );

    let error = factory
        .create(&dsn)
        .err()
        .expect("an InvalidArgumentException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!("{failing_type} endpoint needs to be provided without \"http(s)://\"."),
        error.message()
    );
}
