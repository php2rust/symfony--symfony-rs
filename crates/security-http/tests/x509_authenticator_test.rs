//! Port of `Tests/Authenticator/X509AuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/X509AuthenticatorTest.php

use std::sync::Arc;

use php_value::{Handle, PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::{X509Authenticator, X509Keys};

/// `setUp()`.
struct Setup {
    user_provider: Arc<InMemoryUserProvider>,
    authenticator: X509Authenticator,
}

#[fixture]
fn setup() -> Setup {
    let user_provider = Arc::new(InMemoryUserProvider::default());
    let authenticator = new_authenticator(&user_provider, X509Keys::default());
    Setup {
        user_provider,
        authenticator,
    }
}

fn new_authenticator(
    user_provider: &Arc<InMemoryUserProvider>,
    keys: X509Keys,
) -> X509Authenticator {
    X509Authenticator::new(
        user_provider.clone(),
        Arc::new(TokenStorage::new()),
        "main",
        keys,
        None,
    )
}

/// `createRequest($server)`.
fn create_request(server: PhpArray) -> RequestHandle {
    let parameters = Parameters {
        server,
        ..Default::default()
    };
    Handle::new(Request::new(parameters).unwrap())
}

/// `$this->userProvider->createUser(new InMemoryUser($username, null))`.
fn create_user(user_provider: &InMemoryUserProvider, username: &str) {
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some(username), None, Vec::new(), true).unwrap());
    user_provider.create_user(&user).unwrap();
}

fn authenticated_identifier(authenticator: &X509Authenticator, request: &RequestHandle) -> String {
    let mut passport = authenticator.authenticate(request).unwrap();
    passport.get_user().unwrap().get_user_identifier()
}

#[rstest]
#[case::with_credentials("TheUser", "TheCredentials")]
#[case::without_credentials("TheUser", "")]
fn testAuthentication(setup: Setup, #[case] username: &str, #[case] credentials: &str) {
    let mut server_vars = PhpArray::new();
    if !username.is_empty() {
        server_vars.insert("SSL_CLIENT_S_DN_Email", php_value::Value::from(username));
    }
    if !credentials.is_empty() {
        server_vars.insert("SSL_CLIENT_S_DN", php_value::Value::from(credentials));
    }

    let request = create_request(server_vars);
    assert_eq!(Some(true), setup.authenticator.supports(&request).unwrap());

    create_user(&setup.user_provider, username);

    assert_eq!(
        username,
        authenticated_identifier(&setup.authenticator, &request)
    );
}

#[rstest]
#[case::slash(
    "cert@example.com",
    "CN=Sample certificate DN/emailAddress=cert@example.com"
)]
#[case::slash_plus(
    "cert+something@example.com",
    "CN=Sample certificate DN/emailAddress=cert+something@example.com"
)]
#[case::comma(
    "cert@example.com",
    "CN=Sample certificate DN,emailAddress=cert@example.com"
)]
#[case::comma_plus(
    "cert+something@example.com",
    "CN=Sample certificate DN,emailAddress=cert+something@example.com"
)]
#[case::email_first(
    "cert+something@example.com",
    "emailAddress=cert+something@example.com,CN=Sample certificate DN"
)]
#[case::email_only(
    "cert+something@example.com",
    "emailAddress=cert+something@example.com"
)]
#[case::long_dn(
    "firstname.lastname@mycompany.co.uk",
    "emailAddress=firstname.lastname@mycompany.co.uk,CN=Firstname.Lastname,OU=london,OU=company design and engineering,OU=Issuer London,OU=Roaming,OU=Interactive,OU=Users,OU=Standard,OU=Business,DC=england,DC=core,DC=company,DC=co,DC=uk"
)]
#[case::oid_first(
    "cert@example.com",
    "1.2.840.113549.1.9.1=cert@example.com,CN=Sample certificate DN"
)]
#[case::oid_slash(
    "cert@example.com",
    "CN=Sample certificate DN/1.2.840.113549.1.9.1=cert@example.com"
)]
fn testAuthenticationNoUser(setup: Setup, #[case] email_address: &str, #[case] credentials: &str) {
    let request = create_request(php_array!["SSL_CLIENT_S_DN" => credentials]);

    assert_eq!(Some(true), setup.authenticator.supports(&request).unwrap());

    create_user(&setup.user_provider, email_address);

    assert_eq!(
        email_address,
        authenticated_identifier(&setup.authenticator, &request)
    );
}

#[rstest]
#[case::cn_email("CN=emailAddress=admin@target.example,O=Attacker Corp")]
#[case::ou_email("CN=foo,OU=emailAddress=admin@target.example,O=Attacker")]
#[case::cn_oid("CN=1.2.840.113549.1.9.1=admin@target.example,O=Attacker Corp")]
#[case::ou_oid("CN=foo,OU=1.2.840.113549.1.9.1=admin@target.example,O=Attacker")]
fn testAuthenticationRejectsSpoofedEmailInDn(setup: Setup, #[case] dn: &str) {
    let request = create_request(php_array!["SSL_CLIENT_S_DN" => dn]);

    assert_eq!(Some(false), setup.authenticator.supports(&request).unwrap());
}

#[rstest]
fn testSupportNoData(setup: Setup) {
    let request = create_request(PhpArray::new());

    assert_eq!(Some(false), setup.authenticator.supports(&request).unwrap());
}

#[rstest]
fn testAuthenticationCustomUserKey(setup: Setup) {
    let authenticator = new_authenticator(
        &setup.user_provider,
        X509Keys {
            user_key: "TheUserKey".to_owned(),
            ..X509Keys::default()
        },
    );

    let request = create_request(php_array!["TheUserKey" => "TheUser"]);
    assert_eq!(Some(true), authenticator.supports(&request).unwrap());

    create_user(&setup.user_provider, "TheUser");

    assert_eq!(
        "TheUser",
        authenticated_identifier(&setup.authenticator, &request)
    );
}

#[rstest]
fn testAuthenticationCustomCredentialsKey(setup: Setup) {
    let authenticator = new_authenticator(
        &setup.user_provider,
        X509Keys {
            credentials_key: "TheCertKey".to_owned(),
            ..X509Keys::default()
        },
    );

    let request = create_request(
        php_array!["TheCertKey" => "CN=Sample certificate DN/emailAddress=cert@example.com"],
    );
    assert_eq!(Some(true), authenticator.supports(&request).unwrap());

    create_user(&setup.user_provider, "cert@example.com");

    assert_eq!(
        "cert@example.com",
        authenticated_identifier(&authenticator, &request)
    );
}

#[rstest]
#[case::slash(
    "Sample certificate DN",
    "CN=Sample certificate DN/emailAddress=cert@example.com"
)]
#[case::slash_plus(
    "Sample certificate DN",
    "CN=Sample certificate DN/emailAddress=cert+something@example.com"
)]
#[case::comma(
    "Sample certificate DN",
    "CN=Sample certificate DN,emailAddress=cert@example.com"
)]
#[case::comma_plus(
    "Sample certificate DN",
    "CN=Sample certificate DN,emailAddress=cert+something@example.com"
)]
#[case::email_first(
    "Sample certificate DN",
    "emailAddress=cert+something@example.com,CN=Sample certificate DN"
)]
#[case::long_dn(
    "Firstname.Lastname",
    "emailAddress=firstname.lastname@mycompany.co.uk,CN=Firstname.Lastname,OU=london,OU=company design and engineering,OU=Issuer London,OU=Roaming,OU=Interactive,OU=Users,OU=Standard,OU=Business,DC=england,DC=core,DC=company,DC=co,DC=uk"
)]
#[case::spaces(
    "user1",
    "C=FR, O=My Organization, CN=user1, emailAddress=user1@myorg.fr"
)]
fn testAuthenticationCustomCredentialsUserIdentifier(
    setup: Setup,
    #[case] username: &str,
    #[case] credentials: &str,
) {
    let authenticator = new_authenticator(
        &setup.user_provider,
        X509Keys {
            credential_user_identifier: "CN".to_owned(),
            ..X509Keys::default()
        },
    );

    let request = create_request(php_array!["SSL_CLIENT_S_DN" => credentials]);
    assert_eq!(Some(true), authenticator.supports(&request).unwrap());

    create_user(&setup.user_provider, username);

    assert_eq!(username, authenticated_identifier(&authenticator, &request));
}
