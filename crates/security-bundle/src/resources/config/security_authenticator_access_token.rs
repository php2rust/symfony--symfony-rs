//! The service definitions of `Resources/config/security_authenticator_access_token.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_access_token.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator,
};

const A128_CBCHS256: &str =
    "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128CBCHS256";
const A128_GCM: &str = "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128GCM";
const A192_CBCHS384: &str =
    "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192CBCHS384";
const A192_GCM: &str = "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192GCM";
const A256_CBCHS512: &str =
    "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256CBCHS512";
const A256_GCM: &str = "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256GCM";
const ACCESS_TOKEN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AccessTokenAuthenticator";
const ALGORITHM_MANAGER: &str = "Jose\\Component\\Core\\AlgorithmManager";
const ALGORITHM_MANAGER_FACTORY: &str = "Jose\\Component\\Core\\AlgorithmManagerFactory";
const CHAIN_ACCESS_TOKEN_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\ChainAccessTokenExtractor";
const DPOP_SENDER_CONSTRAINT: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Dpop\\DpopSenderConstraint";
const ECDHES: &str = "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHES";
const ECDHSS: &str = "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHSS";
const ES256: &str = "Jose\\Component\\Signature\\Algorithm\\ES256";
const ES384: &str = "Jose\\Component\\Signature\\Algorithm\\ES384";
const ES512: &str = "Jose\\Component\\Signature\\Algorithm\\ES512";
const FORM_ENCODED_BODY_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\FormEncodedBodyExtractor";
const HEADER_ACCESS_TOKEN_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\HeaderAccessTokenExtractor";
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";
const INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\InsufficientScopeAccessDeniedHandler";
const JWK: &str = "Jose\\Component\\Core\\JWK";
const JWK_SET: &str = "Jose\\Component\\Core\\JWKSet";
const OAUTH2_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\OAuth2\\Oauth2TokenHandler";
const OIDC_TOKEN_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenGenerator";
const OIDC_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler";
const OIDC_USER_INFO_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcUserInfoTokenHandler";
const O_AUTH2_SCOPE_VOTER: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\OAuth2ScopeVoter";
const PROTECTED_RESOURCE_METADATA_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Controller\\ProtectedResourceMetadataController";
const PS256: &str = "Jose\\Component\\Signature\\Algorithm\\PS256";
const PS384: &str = "Jose\\Component\\Signature\\Algorithm\\PS384";
const PS512: &str = "Jose\\Component\\Signature\\Algorithm\\PS512";
const QUERY_ACCESS_TOKEN_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\QueryAccessTokenExtractor";
const RS256: &str = "Jose\\Component\\Signature\\Algorithm\\RS256";
const RS384: &str = "Jose\\Component\\Signature\\Algorithm\\RS384";
const RS512: &str = "Jose\\Component\\Signature\\Algorithm\\RS512";
const RSAOAEP: &str = "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\RSAOAEP";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container.parameters().set(
        "security.access_token.resource_metadata_paths",
        PhpArray::new(),
    )?;
    services.set(
        Some("security.access_token_extractor.header"),
        Some(HEADER_ACCESS_TOKEN_EXTRACTOR),
    )?;
    services
        .set(
            Some("security.access_token_extractor.dpop_header"),
            Some(HEADER_ACCESS_TOKEN_EXTRACTOR),
        )?
        .args(php_array!["Authorization", "DPoP"])?;
    services.set(
        Some("security.access_token_extractor.query_string"),
        Some(QUERY_ACCESS_TOKEN_EXTRACTOR),
    )?;
    services.set(
        Some("security.access_token_extractor.request_body"),
        Some(FORM_ENCODED_BODY_EXTRACTOR),
    )?;
    services
        .set(
            Some("security.authenticator.access_token"),
            Some(ACCESS_TOKEN_AUTHENTICATOR),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("access token handler"),
            abstract_arg("access token extractor"),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null
        ])?;
    services
        .set(
            Some("security.authenticator.access_token.sender_constraint.dpop"),
            Some(DPOP_SENDER_CONSTRAINT),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature algorithms"),
            abstract_arg("proof replay cache"),
            service("clock"),
            abstract_arg("proof lifetime"),
            abstract_arg("allowed time drift"),
            service("logger").null_on_invalid()
        ])?;
    services
        .set(Some("cache.security"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(
            Some("security.authenticator.access_token.protected_resource_metadata_controller"),
            Some(PROTECTED_RESOURCE_METADATA_CONTROLLER),
        )?
        .public()?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.access.oauth2_scope_voter"),
            Some(O_AUTH2_SCOPE_VOTER),
        )?
        .tag("security.voter", php_array!["priority" => 245])?;
    services
        .set(
            Some("security.access_token.access_denied_handler"),
            Some(INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("realm"),
            service("security.access.denied_handler").null_on_invalid(),
            abstract_arg("resource metadata uri"),
            abstract_arg("sender constraint")
        ])?;
    services
        .set(
            Some("security.authenticator.access_token.chain_extractor"),
            Some(CHAIN_ACCESS_TOKEN_EXTRACTOR),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("access token extractors")])?;
    services
        .set(
            Some("security.access_token_handler.oidc_user_info.http_client"),
            Some(HTTP_CLIENT_INTERFACE),
        )?
        .r#abstract(true)?
        .factory(php_array![service("http_client"), "withOptions"])?
        .args(php_array![abstract_arg("http client options")])?;
    services
        .set(
            Some("security.access_token_handler.oidc_user_info"),
            Some(OIDC_USER_INFO_TOKEN_HANDLER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("http client"),
            service("logger").null_on_invalid(),
            abstract_arg("claim")
        ])?;
    services
        .set(
            Some("security.access_token_handler.oidc"),
            Some(OIDC_TOKEN_HANDLER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature algorithm"),
            abstract_arg("signature key"),
            abstract_arg("audience"),
            abstract_arg("issuers"),
            "sub",
            service("logger").null_on_invalid(),
            service("clock"),
            0,
            false
        ])?;
    services
        .set(
            Some("security.access_token_handler.oidc_discovery.http_client"),
            Some(HTTP_CLIENT_INTERFACE),
        )?
        .r#abstract(true)?
        .factory(php_array![service("http_client"), "withOptions"])?
        .args(php_array![abstract_arg("http client options")])?;
    services
        .set(Some("security.access_token_handler.oidc.jwk"), Some(JWK))?
        .r#abstract(true)?
        .deprecate(
            "symfony/security-http",
            "7.1",
            concat!(
                "The \"%service_id%\" service is deprecated. Please use ",
                "\"security.access_token_handler.oidc.jwkset\" instead"
            ),
        )?
        .factory(php_array![JWK, "createFromJson"])?
        .args(php_array![abstract_arg("signature key")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.jwkset"),
            Some(JWK_SET),
        )?
        .r#abstract(true)?
        .factory(php_array![JWK_SET, "createFromJson"])?
        .args(php_array![abstract_arg("signature keyset")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.algorithm_manager_factory"),
            Some(ALGORITHM_MANAGER_FACTORY),
        )?
        .args(php_array![tagged_iterator(
            "security.access_token_handler.oidc.signature_algorithm",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature"),
            Some(ALGORITHM_MANAGER),
        )?
        .r#abstract(true)?
        .factory(php_array![
            service("security.access_token_handler.oidc.algorithm_manager_factory"),
            "create"
        ])?
        .args(php_array![abstract_arg("signature algorithms")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.ES256"),
            Some(ES256),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.ES384"),
            Some(ES384),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.ES512"),
            Some(ES512),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS256"),
            Some(RS256),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS384"),
            Some(RS384),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS512"),
            Some(RS512),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS256"),
            Some(PS256),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS384"),
            Some(PS384),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS512"),
            Some(PS512),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption_algorithm_manager_factory"),
            Some(ALGORITHM_MANAGER_FACTORY),
        )?
        .args(php_array![tagged_iterator(
            "security.access_token_handler.oidc.encryption_algorithm",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption"),
            Some(ALGORITHM_MANAGER),
        )?
        .r#abstract(true)?
        .factory(php_array![
            service("security.access_token_handler.oidc.encryption_algorithm_manager_factory"),
            "create"
        ])?
        .args(php_array![abstract_arg("encryption algorithms")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.RSAOAEP"),
            Some(RSAOAEP),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.ECDHES"),
            Some(ECDHES),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.ECDHSS"),
            Some(ECDHSS),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A128CBCHS256"),
            Some(A128_CBCHS256),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A192CBCHS384"),
            Some(A192_CBCHS384),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A256CBCHS512"),
            Some(A256_CBCHS512),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A128GCM"),
            Some(A128_GCM),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A192GCM"),
            Some(A192_GCM),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A256GCM"),
            Some(A256_GCM),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(Some("cache.security.discovery"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(
            Some("security.access_token_handler.oauth2"),
            Some(OAUTH2_TOKEN_HANDLER),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("http_client"),
            service("logger").null_on_invalid(),
            abstract_arg("audiences"),
            abstract_arg("issuer"),
            abstract_arg("claim"),
            service("clock"),
            abstract_arg("allowed time drift")
        ])?;
    services
        .set(
            Some("security.access_token_handler.oidc.generator"),
            Some(OIDC_TOKEN_GENERATOR),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature algorithm"),
            abstract_arg("signature key"),
            abstract_arg("audience"),
            abstract_arg("issuers"),
            abstract_arg("claim"),
            service("clock")
        ])?;

    Ok(())
}
