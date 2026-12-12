//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_authenticator_access_token.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_access_token.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("security.access_token_extractor.header"),
        Some("Symfony\\Component\\Security\\Http\\AccessToken\\HeaderAccessTokenExtractor"),
    )?;
    services.set(
        Some("security.access_token_extractor.query_string"),
        Some("Symfony\\Component\\Security\\Http\\AccessToken\\QueryAccessTokenExtractor"),
    )?;
    services.set(
        Some("security.access_token_extractor.request_body"),
        Some("Symfony\\Component\\Security\\Http\\AccessToken\\FormEncodedBodyExtractor"),
    )?;
    services
        .set(
            Some("security.authenticator.access_token"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\AccessTokenAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("access token handler"),
            abstract_arg("access token extractor"),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null
        ])?;
    services
        .set(
            Some("security.authenticator.access_token.chain_extractor"),
            Some("Symfony\\Component\\Security\\Http\\AccessToken\\ChainAccessTokenExtractor"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("access token extractors")])?;
    services
        .set(
            Some("security.access_token_handler.oidc_user_info.http_client"),
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )?
        .r#abstract(true)?
        .factory(php_array![service("http_client"), "withOptions"])?
        .args(php_array![abstract_arg("http client options")])?;
    services
        .set(
            Some("security.access_token_handler.oidc_user_info"),
            Some("Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcUserInfoTokenHandler"),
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
            Some("Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature algorithm"),
            abstract_arg("signature key"),
            abstract_arg("audience"),
            abstract_arg("issuers"),
            "sub",
            service("logger").null_on_invalid(),
            service("clock")
        ])?;
    services
        .set(
            Some("security.access_token_handler.oidc_discovery.http_client"),
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )?
        .r#abstract(true)?
        .factory(php_array![service("http_client"), "withOptions"])?
        .args(php_array![abstract_arg("http client options")])?;
    services
        .set(Some("security.access_token_handler.oidc.jwk"), Some("Jose\\Component\\Core\\JWK"))?
        .r#abstract(true)?
        .deprecate("symfony/security-http", "7.1", "The \"%service_id%\" service is deprecated. Please use \"security.access_token_handler.oidc.jwkset\" instead")?
        .factory(php_array!["Jose\\Component\\Core\\JWK", "createFromJson"])?
        .args(php_array![abstract_arg("signature key")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.jwkset"),
            Some("Jose\\Component\\Core\\JWKSet"),
        )?
        .r#abstract(true)?
        .factory(php_array![
            "Jose\\Component\\Core\\JWKSet",
            "createFromJson"
        ])?
        .args(php_array![abstract_arg("signature keyset")])?;
    services
        .set(
            Some("security.access_token_handler.oidc.algorithm_manager_factory"),
            Some("Jose\\Component\\Core\\AlgorithmManagerFactory"),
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
            Some("Jose\\Component\\Core\\AlgorithmManager"),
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
            Some("Jose\\Component\\Signature\\Algorithm\\ES256"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.ES384"),
            Some("Jose\\Component\\Signature\\Algorithm\\ES384"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.ES512"),
            Some("Jose\\Component\\Signature\\Algorithm\\ES512"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS256"),
            Some("Jose\\Component\\Signature\\Algorithm\\RS256"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS384"),
            Some("Jose\\Component\\Signature\\Algorithm\\RS384"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.RS512"),
            Some("Jose\\Component\\Signature\\Algorithm\\RS512"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS256"),
            Some("Jose\\Component\\Signature\\Algorithm\\PS256"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS384"),
            Some("Jose\\Component\\Signature\\Algorithm\\PS384"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.signature.PS512"),
            Some("Jose\\Component\\Signature\\Algorithm\\PS512"),
        )?
        .tag(
            "security.access_token_handler.oidc.signature_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption_algorithm_manager_factory"),
            Some("Jose\\Component\\Core\\AlgorithmManagerFactory"),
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
            Some("Jose\\Component\\Core\\AlgorithmManager"),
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
            Some("Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\RSAOAEP"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.ECDHES"),
            Some("Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHES"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.ECDHSS"),
            Some("Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHSS"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A128CBCHS256"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128CBCHS256"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A192CBCHS384"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192CBCHS384"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A256CBCHS512"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256CBCHS512"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A128GCM"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128GCM"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A192GCM"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192GCM"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oidc.encryption.A256GCM"),
            Some("Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256GCM"),
        )?
        .tag(
            "security.access_token_handler.oidc.encryption_algorithm",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.access_token_handler.oauth2"),
            Some("Symfony\\Component\\Security\\Http\\AccessToken\\OAuth2\\Oauth2TokenHandler"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("http_client"),
            service("logger").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.access_token_handler.oidc.generator"),
            Some("Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenGenerator"),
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
