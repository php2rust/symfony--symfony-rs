//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\AccessTokenFactory.php:
//! the `access_token` firewall key (`security.authenticator.access_token.<firewall>`,
//! its token extractors and its token handler).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/AccessTokenFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_security_http::util::secure_url::is_secure_url;

use super::authenticator_factory_interface::Authenticators;
use super::{AbstractFactory, AuthenticatorFactoryInterface};
use crate::dependency_injection::security::access_token::TokenHandlerFactoryInterface;
use crate::dependency_injection::security::access_token::oidc_token_handler_factory::JOSE_ALGORITHM;
use crate::dependency_injection::security_extension::{
    get, invalid_configuration, ref_value, string,
};
use crate::php::isset;

/// `AccessTokenFactory::WELL_KNOWN_PATH`.
const WELL_KNOWN_PATH: &str = "/.well-known/oauth-protected-resource";

/// `AccessTokenFactory::HANDLERS_READING_NOTHING_OF_THE_TOKEN`: the token
/// handlers that read nothing of the access token itself, so that the
/// `cnf` claim a sender-constrained token names its key in never reaches
/// the sender constraint: `oidc_user_info` reads the claims a provider
/// answers about the user, `cas` the ticket it validates.
const HANDLERS_READING_NOTHING_OF_THE_TOKEN: [&str; 2] = ["oidc_user_info", "cas"];

/// `AccessTokenFactory::EXTRACTOR_ALIASES`.
fn extractor_alias(extractor: &str) -> Option<&'static str> {
    Some(match extractor {
        "query_string" => "security.access_token_extractor.query_string",
        "request_body" => "security.access_token_extractor.request_body",
        "header" => "security.access_token_extractor.header",
        _ => return None,
    })
}

/// `AccessTokenFactory::BEARER_METHODS`: the RFC 6750 method each built-in
/// extractor implements, as named by the `bearer_methods_supported`
/// metadata parameter of RFC 9728, Section 2.
fn bearer_method(extractor: &str) -> Option<&'static str> {
    Some(match extractor {
        "security.access_token_extractor.header"
        | "security.access_token_extractor.dpop_header" => "header",
        "security.access_token_extractor.request_body" => "body",
        "security.access_token_extractor.query_string" => "query",
        _ => return None,
    })
}

/// `final class AccessTokenFactory extends AbstractFactory implements
/// StatelessAuthenticatorFactoryInterface`.
#[derive(Debug, Clone)]
pub struct AccessTokenFactory {
    parent: AbstractFactory,
    token_handler_factories: Vec<Arc<dyn TokenHandlerFactoryInterface>>,
}

impl AccessTokenFactory {
    /// `AccessTokenFactory::PRIORITY`.
    const PRIORITY: i64 = -40;

    /// `new AccessTokenFactory($tokenHandlerFactories)`.
    pub fn new(token_handler_factories: Vec<Arc<dyn TokenHandlerFactoryInterface>>) -> Self {
        Self {
            parent: AbstractFactory::empty(),
            token_handler_factories,
        }
    }

    /// `createFallbackAccessDeniedHandler()`: registers the access denied
    /// handler the firewall falls back on, unless it configures one of its
    /// own, so that a denial caused by a missing scope gets the RFC 6750
    /// §3.1 `insufficient_scope` challenge.
    fn create_fallback_access_denied_handler(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        realm: &Value,
        resource_metadata_uri: Value,
        sender_constraint: Value,
    ) -> Result<()> {
        let handler = container.set_definition(
            &format!("security.fallback_access_denied_handler.{firewall_name}"),
            Definition::child("security.access_token.access_denied_handler"),
        )?;
        handler.replace_argument(0, realm.clone())?;
        handler.replace_argument(2, resource_metadata_uri)?;
        handler.replace_argument(3, sender_constraint)?;
        Ok(())
    }

    /// `createSenderConstraint()`: registers what a request has to prove
    /// possession of for the access token it presents to be accepted, and
    /// returns its service id; `None` when the firewall accepts bearer
    /// tokens, which is the default.
    ///
    /// `token_handler` is the key of the configured token handler, which
    /// decides whether a bound token can be recognized for one at all.
    fn create_sender_constraint(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        token_handler: &str,
    ) -> Result<Option<String>> {
        if !get(config, "enabled").is_truthy() {
            return Ok(None);
        }

        if !container.will_be_available(
            "web-token/jwt-library",
            JOSE_ALGORITHM,
            &["symfony/security-bundle"],
        ) {
            return Err(invalid_configuration(
                "You cannot use the \"dpop\" option since \"web-token/jwt-library\" is not installed. Try running \"composer require web-token/jwt-library\".",
            ));
        }

        if HANDLERS_READING_NOTHING_OF_THE_TOKEN.contains(&token_handler) {
            return Err(invalid_configuration(format!(
                "The \"dpop\" option of the \"{firewall_name}\" firewall cannot be used with the \"{token_handler}\" token handler: an access token bound to a key names it in its own \"cnf\" claim (RFC 7800, Section 3.1), which this handler never reads, so every request would be refused. Use the \"oidc\" or the \"oauth2\" token handler, or one of your own putting the claims of the token on the user badge."
            )));
        }

        let sender_constraint_id =
            format!("security.authenticator.access_token.sender_constraint.dpop.{firewall_name}");
        let definition = container.set_definition(
            &sender_constraint_id,
            Definition::child("security.authenticator.access_token.sender_constraint.dpop"),
        )?;
        let signature = Definition::child("security.access_token_handler.oidc.signature");
        signature.replace_argument(0, get(config, "algorithms").clone())?;
        definition.replace_argument(0, signature)?;
        definition.replace_argument(1, ref_value(&string(get(config, "cache"))))?;
        definition.replace_argument(3, get(config, "proof_lifetime").clone())?;
        definition.replace_argument(4, get(config, "allowed_time_drift").clone())?;

        Ok(Some(sender_constraint_id))
    }

    /// `createResourceMetadata()`: registers the RFC 9728 metadata
    /// document of the firewall and the route serving it, and returns the
    /// URL to advertise for it in the `WWW-Authenticate` header.
    fn create_resource_metadata(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        firewall: &PhpArray,
    ) -> Result<String> {
        let section =
            |config: &PhpArray, key: &str| get(config, key).as_array().cloned().unwrap_or_default();
        let config = section(firewall, "resource_metadata");
        let token_handler = section(firewall, "token_handler");
        let dpop = section(firewall, "dpop");

        let parts = match get(&config, "resource") {
            Value::Null => None,
            resource => parse_url(string(resource).as_bytes()),
        }
        .unwrap_or_default();
        let text = |part: &Option<Vec<u8>>| {
            part.as_ref()
                .map(|part| String::from_utf8_lossy(part).into_owned())
        };

        // RFC 9728, Section 3.1: the well-known path is inserted between the host component
        // and the path and query components, the terminating slash of the host removed first;
        // an identifier that pins no origin leaves the URL to be resolved against the request
        let origin = text(&parts.host).map_or_else(String::new, |host| {
            let port = parts
                .port
                .map_or_else(String::new, |port| format!(":{port}"));
            format!("{}://{host}{port}", text(&parts.scheme).unwrap_or_default())
        });
        let path = format!(
            "{WELL_KNOWN_PATH}{}",
            text(&parts.path).unwrap_or_default().trim_end_matches('/')
        );
        let query = text(&parts.query).map_or_else(String::new, |query| format!("?{query}"));
        let uri = format!("{origin}{path}{query}");

        add_parameter_entry(
            container,
            "security.access_token.resource_metadata_paths",
            firewall_name,
            Some(Value::from(path)),
        )?;

        // every parameter the firewall configuration already carries is derived from it, so
        // that the document keeps describing what the firewall enforces instead of a copy of
        // it kept in sync by hand; a protocol feature added later derives its own the same way
        let or_else = |key: &str, default: &dyn Fn() -> Value| match get(&config, key) {
            value if value.is_truthy() => value.clone(),
            _ => default(),
        };
        let issuers = || {
            let oidc = section(&token_handler, "oidc");
            let oauth2 = section(&token_handler, "oauth2");
            if isset(&oidc, "issuers") {
                get(&oidc, "issuers").clone()
            } else if isset(&oauth2, "issuer") {
                Value::Array(php_array![get(&oauth2, "issuer").clone()])
            } else {
                Value::Array(PhpArray::new())
            }
        };
        let dpop_enabled = get(&dpop, "enabled").is_truthy();
        let metadata = php_array![
            "resource" => get(&config, "resource").clone(),
            "authorization_servers" => or_else("authorization_servers", &issuers),
            "jwks_uri" => get(&config, "jwks_uri").clone(),
            "scopes_supported" => get(&config, "scopes_supported").clone(),
            "bearer_methods_supported" => or_else(
                "bearer_methods_supported",
                &|| Self::create_bearer_methods(get(firewall, "token_extractors")),
            ),
            "resource_name" => get(&config, "resource_name").clone(),
            "resource_documentation" => get(&config, "resource_documentation").clone(),
            "resource_policy_uri" => get(&config, "resource_policy_uri").clone(),
            "resource_tos_uri" => get(&config, "resource_tos_uri").clone(),
            "dpop_signing_alg_values_supported" => if dpop_enabled {
                get(&dpop, "algorithms").clone()
            } else {
                Value::Null
            },
            "dpop_bound_access_tokens_required" => if dpop_enabled {
                Value::Bool(true)
            } else {
                Value::Null
            },
        ];
        // RFC 9728, Section 3.2: a metadata parameter with zero values is omitted
        let mut document = PhpArray::new();
        for (key, value) in metadata.iter() {
            if !value.is_null() && !value.as_array().is_some_and(PhpArray::is_empty) {
                document.insert(key.clone(), value.clone());
            }
        }

        let controller = container.get_definition(
            "security.authenticator.access_token.protected_resource_metadata_controller",
        )?;
        let mut documents = controller
            .argument(0)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        if documents.get(&Key::from(firewall_name)).is_none() {
            documents.insert(firewall_name, Value::Array(document));
        }
        controller.replace_argument(0, Value::Array(documents))?;

        Ok(uri)
    }

    /// `createBearerMethods($extractors)`.
    fn create_bearer_methods(extractors: &Value) -> Value {
        let mut methods: Vec<&str> = Vec::new();
        for (_, extractor) in extractors.as_array().into_iter().flat_map(PhpArray::iter) {
            let extractor = string(extractor);
            // a custom extractor implements a method this configuration cannot name, so it
            // contributes nothing rather than making the document claim something wrong
            if let Some(method) = bearer_method(extractor_alias(&extractor).unwrap_or(&extractor))
                && !methods.contains(&method)
            {
                methods.push(method);
            }
        }

        Value::Array(PhpArray::list(methods.into_iter().map(Value::from)))
    }

    /// `createExtractor($container, $firewallName, $extractors, $senderConstrained)`.
    ///
    /// `sender_constrained` is whether the tokens of this firewall are
    /// bound to what the request has to prove possession of, which changes
    /// what the `header` extractor reads: RFC 9449, Section 7.1 presents a
    /// bound token under the `DPoP` scheme.
    fn create_extractor(
        container: &mut ContainerBuilder,
        firewall_name: &str,
        extractors: &Value,
        sender_constrained: bool,
    ) -> Result<String> {
        let extractors: Vec<String> = extractors.as_array().map_or_else(Vec::new, |a| {
            a.iter()
                .map(|(_, extractor)| {
                    let extractor = string(extractor);
                    // the header extractor of a sender-constrained firewall reads the scheme a bound token is presented under,
                    // whether it was named by its alias or by the service id the default carries
                    if sender_constrained
                        && matches!(
                            extractor.as_str(),
                            "header" | "security.access_token_extractor.header"
                        )
                    {
                        return "security.access_token_extractor.dpop_header".to_owned();
                    }
                    extractor_alias(&extractor).map_or(extractor, str::to_owned)
                })
                .collect()
        });

        if let [extractor] = extractors.as_slice() {
            return Ok(extractor.clone());
        }
        let extractor_id =
            format!("security.authenticator.access_token.chain_extractor.{firewall_name}");
        container
            .set_definition(
                &extractor_id,
                Definition::child("security.authenticator.access_token.chain_extractor"),
            )?
            .replace_argument(
                0,
                Value::Array(PhpArray::list(extractors.iter().map(|id| ref_value(id)))),
            )?;

        Ok(extractor_id)
    }

    /// `createTokenHandler($container, $firewallName, $config, $userProviderId)`.
    fn create_token_handler(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
    ) -> Result<String> {
        let id = format!("security.access_token_handler.{firewall_name}");
        let Some((key, value)) = config.iter().next() else {
            return Ok(id);
        };
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();

        for factory in &self.token_handler_factories {
            if key != factory.get_key() {
                continue;
            }

            factory.create(container, &id, value)?;
        }

        Ok(id)
    }
}

/// An `InvalidConfigurationException` thrown in a validation closure.
fn invalid(message: &str) -> ConfigError {
    ConfigError::new(ConfigClass::InvalidConfiguration, message)
}

/// `$parameter[$firewallName] = $value` on an array parameter that may not
/// exist yet. With no value, the parameter is only set.
pub(super) fn add_parameter_entry(
    container: &mut ContainerBuilder,
    parameter: &str,
    firewall_name: &str,
    value: Option<Value>,
) -> Result<()> {
    let mut entries = if container.has_parameter(parameter) {
        container
            .get_parameter(parameter)?
            .as_array()
            .cloned()
            .unwrap_or_default()
    } else {
        PhpArray::new()
    };
    if let Some(value) = value {
        entries.insert(firewall_name, value);
    }
    container.set_parameter(parameter, Value::Array(entries))
}

/// `finalizeTokenHandler($config)`.
fn finalize_token_handler(config: Value) -> Result<Value, ConfigError> {
    let Value::Array(mut config) = config else {
        return Ok(config);
    };
    let invalid_argument = |message: &str| ConfigError::new(ConfigClass::InvalidArgument, message);
    let resource = get(&config, "resource_metadata")
        .as_array()
        .map_or(Value::Null, |metadata| get(metadata, "resource").clone());
    let default_audience = if resource.is_null() || string(&resource).starts_with('/') {
        PhpArray::new()
    } else {
        php_array![resource]
    };

    let mut token_handler = get(&config, "token_handler")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let key = if isset(&token_handler, "oidc") {
        "oidc"
    } else if isset(&token_handler, "oauth2") {
        "oauth2"
    } else {
        return Ok(Value::Array(config));
    };
    let mut handler = get(&token_handler, key)
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !get(&handler, "audience").is_truthy() {
        handler.insert("audience", Value::Array(default_audience));
    }
    let has_audience = get(&handler, "audience").is_truthy();

    if key == "oidc" {
        if !has_audience {
            return Err(invalid_argument(
                "You must set the \"audience\" of the \"oidc\" token handler when the \"resource\" of \"resource_metadata\" is not a URL.",
            ));
        }
    } else if get(&handler, "response_signature")
        .as_array()
        .is_some_and(|signature| get(signature, "enabled").is_truthy())
        && (get(&handler, "issuer").is_null() || !has_audience)
    {
        return Err(invalid_argument(
            "The \"issuer\" and \"audience\" options of the \"oauth2\" token handler are required when \"response_signature\" is enabled: RFC 9701 §5 makes \"iss\" and \"aud\" mandatory claims of the response.",
        ));
    }

    token_handler.insert(key, Value::Array(handler));
    config.insert("token_handler", Value::Array(token_handler));
    Ok(Value::Array(config))
}

/// The check of `resource_metadata.resource`.
fn is_invalid_resource(v: &Value) -> bool {
    let v = string(v);
    let Some(parts) = parse_url(v.as_bytes()) else {
        return true;
    };

    // a path is resolved against the origin the document is served from, as the
    // default identifier is, so that one value fits every host of the application
    if parts.scheme.is_none() && parts.host.is_none() && v.starts_with('/') {
        return parts.fragment.is_some();
    }

    // RFC 9728, Section 3.1 derives the well-known path from the path
    // component of this identifier, and the route carrying that path is
    // declared at build time, so a value parsing as no URL at all leaves
    // the document and the route disagreeing; its env vars are resolved
    // before this check, which is why the node resolves at compile time
    if parts.scheme.is_none() || parts.host.is_none() {
        return true;
    }

    // a query component is only a SHOULD NOT, which RFC 8707, Section 2
    // relaxes for the cases that need one, so it is accepted here
    parts.fragment.is_some() || !is_secure_url(&v)
}

/// The `resource_metadata` node.
fn add_resource_metadata<P: Clone>(node: &ArrayNodeDefinition<P>) -> Result<(), ConfigError> {
    let children = node
        .info("Declaring this node serves the RFC 9728 protected resource metadata document of the firewall at \"/.well-known/oauth-protected-resource\" and advertises its URL in the \"resource_metadata\" parameter of the \"WWW-Authenticate\" header, which is how a client discovers where to get a token this firewall accepts. The route is declared by the \"security.route_loader\" service, which the application must import. Make sure the route is reachable without a token.")
        .treat_null_like(Value::Array(PhpArray::new()))
        .children();
    children
        .scalar_node("resource")?
        .default_null()?
        .resolves_at_compile_time(true)
        .info("The resource identifier of this firewall: an HTTPS URL without a fragment (e.g. \"https://example.com/api\"), read when the container is compiled, or a path (e.g. \"/api\") resolved against the origin of the request. Its path is inserted after the well-known path, as RFC 9728, Section 3.1 prescribes. Defaults to the origin of the request, which is what a firewall covering a whole application wants.")
        .validate()
        .if_true_with(is_invalid_resource)
        .then_invalid("The protected resource \"resource\" identifier must be an HTTPS URL without a fragment, as RFC 9728, Section 1.2 requires, or a path (got %s). A loopback host (localhost, 127.0.0.1, ::1, *.localhost) is accepted over HTTP for local development. The value is read when the container is compiled, so the container must be rebuilt when its env vars change; give a path (e.g. \"/v1\") to resolve it against the origin of the request instead.")
        .end()?;
    let empty = || Value::Array(PhpArray::new());
    children
        .array_node("authorization_servers", Some("authorization_server"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .default_value(empty())?
        .info("The issuer identifiers of the authorization servers issuing the access tokens this firewall accepts (e.g. \"https://accounts.example.com\"). This is what tells a client holding no token where to go and get one. Defaults to the issuers of the \"oidc\" or \"oauth2\" token handler.")
        .scalar_prototype()?;
    children
        .scalar_node("jwks_uri")?
        .default_null()?
        .info("URL of the JWK Set holding the keys this resource signs its own responses with. Unrelated to the keys the access tokens are verified against, which belong to the authorization server.");
    children
        .array_node("scopes_supported", Some("scope"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .default_value(empty())?
        .info("The scope values this resource uses, one entry per scope.")
        .scalar_prototype()?;
    children
        .array_node("bearer_methods_supported", Some("bearer_method"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .default_value(empty())?
        .info("The ways this resource accepts to be handed a bearer token, among \"header\", \"body\" and \"query\" (RFC 6750, Sections 2.1 to 2.3). Deduced from \"token_extractors\" when left empty; set it explicitly when a custom extractor makes that deduction incomplete.")
        .enum_prototype()?
        .values(vec![
            Value::from("header"),
            Value::from("body"),
            Value::from("query"),
        ])?;
    for (name, info) in [
        (
            "resource_name",
            "Human-readable name of this resource, meant to be displayed to the end user.",
        ),
        (
            "resource_documentation",
            "URL of the developer documentation of this resource.",
        ),
        (
            "resource_policy_uri",
            "URL of the policy telling how the client may use the data this resource exposes.",
        ),
        (
            "resource_tos_uri",
            "URL of the terms of service of this resource.",
        ),
    ] {
        children.scalar_node(name)?.default_null()?.info(info);
    }
    Ok(())
}

/// The `dpop` node.
fn add_dpop<P: Clone>(node: &ArrayNodeDefinition<P>) -> Result<(), ConfigError> {
    let children = node
        .can_be_enabled(None)?
        .info("Accepts only the access tokens bound to a key the request proves it holds (DPoP), presented under the \"DPoP\" scheme.")
        .children();
    children
        .array_node("algorithms", Some("algorithm"))?
        .info("The algorithms a proof may be signed with, announced in the challenge. \"PS256\", \"PS384\" and \"PS512\" need the GMP or BCMath extension.")
        .default_value(Value::Array(php_array!["ES256", "RS256"]))?
        .requires_at_least_one_element()
        .scalar_prototype()?
        .cannot_be_empty()?;
    children
        .scalar_node("cache")?
        .resolves_at_compile_time(true)
        .info("The cache pool proofs are remembered in to refuse a replay, shared by all the instances of the application.")
        .default_value(Value::from("cache.security"))?
        .cannot_be_empty()?;
    children
        .integer_node("proof_lifetime")?
        .info("How long a proof is accepted after its \"iat\", in seconds.")
        .default_value(Value::Int(60))?
        .min(1)?;
    children
        .integer_node("allowed_time_drift")?
        .info("Allowed time drift in seconds for the \"iat\" of a proof, both ways.")
        .default_value(Value::Int(5))?
        .min(0)?;
    Ok(())
}

impl AuthenticatorFactoryInterface for AccessTokenFactory {
    fn get_priority(&self) -> i64 {
        Self::PRIORITY
    }

    fn get_key(&self) -> &'static str {
        "access_token"
    }

    fn add_configuration(&self, node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(node)?;

        node.validate().always_then(finalize_token_handler).end()?;

        let builder = node.children();
        builder.scalar_node("realm")?.default_null()?;
        builder
            .array_node("token_extractors", Some("token_extractor"))?
            .resolves_at_compile_time(true)
            .accept_and_wrap(&[ExprType::String], None)?
            .cannot_be_empty()?
            .default_value(Value::Array(php_array![
                "security.access_token_extractor.header"
            ]))?
            .scalar_prototype()?;

        let token_handler = builder
            .array_node("token_handler", None)?
            .example(Value::Array(php_array![
                "id" => "App\\Security\\CustomTokenHandler"
            ]))?
            .accept_and_wrap(&[ExprType::String], Some(b"id"))?;
        token_handler
            .validate()
            .if_true_with(|v| v.as_array().is_some_and(|a| 1 < a.len()))
            .then(|_| Err(invalid("You cannot configure multiple token handlers.")))
            .end()?;
        // "isRequired" must be set otherwise the following custom validation is not called
        token_handler.is_required()?;
        token_handler
            .validate()
            .if_true_with(|v| v.as_array().is_some_and(PhpArray::is_empty))
            .then(|_| Err(invalid("You must set a token handler.")))
            .end()?;
        let token_handler_node_builder = token_handler.children();

        for factory in &self.token_handler_factories {
            factory.add_configuration(&token_handler_node_builder)?;
        }

        add_resource_metadata(&builder.array_node("resource_metadata", None)?)?;
        add_dpop(&builder.array_node("dpop", None)?)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        let success_handler = if isset(config, "success_handler") {
            ref_value(&self.parent.create_authentication_success_handler(
                key,
                container,
                firewall_name,
                config,
            )?)
        } else {
            Value::Null
        };
        let failure_handler = if isset(config, "failure_handler") {
            ref_value(&self.parent.create_authentication_failure_handler(
                key,
                container,
                firewall_name,
                config,
            )?)
        } else {
            Value::Null
        };
        let authenticator_id = format!("security.authenticator.access_token.{firewall_name}");
        let token_handler = get(config, "token_handler")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let handler_key = token_handler.keys().next().map_or_else(String::new, |key| {
            String::from_utf8_lossy(&key.bytes()).into_owned()
        });
        let dpop = get(config, "dpop").as_array().cloned().unwrap_or_default();
        let sender_constraint =
            Self::create_sender_constraint(container, firewall_name, &dpop, &handler_key)?
                .as_deref()
                .map_or(Value::Null, ref_value);
        let extractor_id = Self::create_extractor(
            container,
            firewall_name,
            get(config, "token_extractors"),
            !sender_constraint.is_null(),
        )?;
        let token_handler_id =
            self.create_token_handler(container, firewall_name, &token_handler)?;

        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.access_token"),
        )?;
        authenticator.replace_argument(0, ref_value(&token_handler_id))?;
        authenticator.replace_argument(1, ref_value(&extractor_id))?;
        authenticator.replace_argument(
            2,
            user_provider_id
                .filter(|id| !id.is_empty() && *id != "0")
                .map_or(Value::Null, ref_value),
        )?;
        authenticator.replace_argument(3, success_handler)?;
        authenticator.replace_argument(4, failure_handler)?;
        authenticator.replace_argument(5, get(config, "realm").clone())?;
        let resource_metadata_uri = if isset(config, "resource_metadata") {
            Value::from(Self::create_resource_metadata(
                container,
                firewall_name,
                config,
            )?)
        } else {
            Value::Null
        };
        authenticator.replace_argument(6, resource_metadata_uri.clone())?;
        authenticator.replace_argument(7, sender_constraint.clone())?;

        Self::create_fallback_access_denied_handler(
            container,
            firewall_name,
            get(config, "realm"),
            resource_metadata_uri,
            sender_constraint,
        )?;

        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }

    fn is_stateless(&self) -> bool {
        true
    }
}
