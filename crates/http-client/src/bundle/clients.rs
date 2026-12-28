//! Port of `HttpClientBundle::loadExtension()`: the default client, the
//! scoped clients and their decorators.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client HttpClientBundle.php

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::bundle_support::config::{
    Classes, array, at, get, key, merge, string,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, Reference, Result,
};

const CLIENT_INTERFACE: &str = "Psr\\Http\\Client\\ClientInterface";
const HTTP_ASYNC_CLIENT: &str = "Http\\Client\\HttpAsyncClient";
const GUZZLE_URI_TEMPLATE: &str = "GuzzleHttp\\UriTemplate\\UriTemplate";
const RIZE_URI_TEMPLATE: &str = "Rize\\UriTemplate";
const MOCK_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\MockHttpClient";
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";
const SCOPING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";
const URI_TEMPLATE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\UriTemplateHttpClient";
const CHUNK_CACHE_ITEM_NOT_FOUND: &str =
    "Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException";
const CACHING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";
const LIMITER_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterInterface";
const THROTTLING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ThrottlingHttpClient";
const GENERIC_RETRY_STRATEGY: &str = "Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const RETRYABLE_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\RetryableHttpClient";

/// `$cachingOptions['cache_pool']`.
fn cache_pool(caching_options: &Value) -> String {
    caching_options
        .as_array()
        .map_or_default(|options| string(get(options, "cache_pool")))
}

/// Clients of the same cache pool don't share cached responses, since the
/// cache key doesn't contain all their options, like custom headers.
fn separate_cached_responses(c: &ContainerBuilder, cache_pools: &[(String, String)]) -> Result<()> {
    for (name, cache_pool) in cache_pools {
        if cache_pools.iter().filter(|(_, p)| p == cache_pool).count() > 1 {
            let pool = Definition::new(Some(TAG_AWARE_CACHE_INTERFACE), PhpArray::new());
            pool.set_factory(php_array![
                Reference::new(cache_pool.as_str()),
                "withSubNamespace"
            ])
            .set_arguments(php_array![Value::string(rawurlencode(name.as_bytes()))]);
            c.get_definition(&format!("{name}.caching"))?
                .replace_argument(1, pool)?;
        }
    }
    Ok(())
}

/// `$array[$key] ?? $default`, removed from the array (`unset()`).
fn take(array: &mut PhpArray, key: &str, default: Value) -> Value {
    let value = array.remove(&Key::from(key)).unwrap_or(Value::Null);
    if value.is_null() { default } else { value }
}

/// `['enabled' => false]`.
fn disabled() -> Value {
    Value::Array(php_array!["enabled" => false])
}

/// `loadExtension()` from the services of `http_client.php` on, up to the
/// recorder.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_clients(config: &PhpArray, c: &mut ContainerBuilder) -> Result<()> {
    let classes = Classes(c.class_registry());

    let mut options = array(config, "default_options");
    let caching_options = take(&mut options, "caching", disabled());
    let rate_limiter = take(&mut options, "rate_limiter", Value::Null);
    let retry_options = take(&mut options, "retry_failed", disabled());
    let default_uri_template_vars = take(&mut options, "vars", Value::Array(PhpArray::new()));
    let max_host_connections = match get(config, "max_host_connections") {
        Value::Null => Value::from(6),
        other => other.clone(),
    };
    c.get_definition("http_client.transport")?
        .set_arguments(PhpArray::list([
            Value::Array(options.clone()),
            max_host_connections,
            Value::from(0),
        ]));

    let has_psr18 = classes.will_be_available(
        "psr/http-client",
        CLIENT_INTERFACE,
        &["symfony/http-client"],
    );
    if !has_psr18 {
        c.remove_definition("psr18.http_client");
        c.remove_alias(CLIENT_INTERFACE);
    }

    let has_httplug = classes.will_be_available(
        "php-http/httplug",
        HTTP_ASYNC_CLIENT,
        &["symfony/http-client"],
    );
    if !has_httplug {
        c.remove_definition("httplug.http_client");
        c.remove_alias(HTTP_ASYNC_CLIENT);
    }

    let mut cache_pools: Vec<(String, String)> = Vec::new();

    if is_enabled(&caching_options) {
        cache_pools.push(("http_client".to_owned(), cache_pool(&caching_options)));
        register_caching_client(c, &classes, &caching_options, &options, "http_client")?;
    }

    if !rate_limiter.is_null() {
        register_throttling_client(c, &classes, &string(&rate_limiter), "http_client")?;
    }

    if is_enabled(&retry_options) {
        let default_base_uris = retry_options
            .as_array()
            .map_or_default(|options| array(options, "base_uris"));
        register_retryable_client(
            c,
            &classes,
            &retry_options,
            &default_base_uris,
            "http_client",
        )?;
    }

    if classes.will_be_available("guzzlehttp/uri-template", GUZZLE_URI_TEMPLATE, &[]) {
        c.set_alias(
            "http_client.uri_template_expander",
            "http_client.uri_template_expander.guzzle",
        )?;
    } else if classes.will_be_available("rize/uri-template", RIZE_URI_TEMPLATE, &[]) {
        c.set_alias(
            "http_client.uri_template_expander",
            "http_client.uri_template_expander.rize",
        )?;
    }

    c.get_definition("http_client.uri_template")?
        .set_argument(2, default_uri_template_vars.clone());

    let default_mock_response_factory = get(config, "mock_response_factory").clone();
    let mut default_transport_id = if !default_mock_response_factory.is_truthy() {
        "http_client.transport".to_owned()
    } else if let Value::String(factory) = &default_mock_response_factory {
        let factory = factory.to_string_lossy();
        let id = format!(".http_client.mock_transport.{factory}");
        register_mock_transport(c, &id, &factory)?;
        id
    } else {
        "http_client.mock_transport".to_owned()
    };

    let mut real_transport_id = "http_client.transport";

    if default_transport_id != "http_client.transport" {
        // Decorate "http_client.transport" instead of replacing it as the transport of "http_client", so that
        // decorators registered on "http_client.transport" remain in the chain when a mock factory is configured.
        // The highest priority makes the mock the innermost decorator: decorators keep running around it whatever
        // their own priority. The undecorated transport stays available under "http_client.transport.real" for
        // scoped clients that opt out with "mock_response_factory: false".
        real_transport_id = "http_client.transport.real";
        c.get_definition(&default_transport_id)?
            .set_decorated_service(
                Some("http_client.transport"),
                Some(real_transport_id),
                i64::MAX,
                InvalidBehavior::Exception,
            )?;
        "http_client.transport".clone_into(&mut default_transport_id);
    }

    for (name, scope_config) in array(config, "scoped_clients").iter() {
        let name = key(name);
        if c.has(&name) {
            return Err(Error::invalid_argument(format!(
                "Invalid scope name: \"{name}\" is reserved."
            )));
        }

        let mut scope_config = scope_config.as_array().cloned().unwrap_or_default();
        let scope = take(&mut scope_config, "scope", Value::Null);
        let caching_options = take(&mut scope_config, "caching", disabled());
        let rate_limiter = take(&mut scope_config, "rate_limiter", Value::Null);
        let retry_options = take(&mut scope_config, "retry_failed", disabled());

        // the base URI is the first one tried and the configured list holds the fallbacks; the
        // scoping and the retryable clients must agree on the whole set
        let mut base_uris = retry_options
            .as_array()
            .map_or_default(|options| array(options, "base_uris"));
        if !base_uris.is_empty() {
            base_uris = merge(
                &PhpArray::list([get(&scope_config, "base_uri").clone()]),
                &base_uris,
            );
        }

        let mock_response_factory = match get(&scope_config, "mock_response_factory") {
            Value::Null => default_mock_response_factory.clone(),
            other => other.clone(),
        };
        let transport_id = if mock_response_factory.identical(&Value::Bool(false)) {
            real_transport_id.to_owned()
        } else if mock_response_factory.identical(&default_mock_response_factory) {
            default_transport_id.clone()
        } else if let Value::String(factory) = &mock_response_factory {
            let factory = factory.to_string_lossy();
            let id = format!(".http_client.mock_transport.{factory}");
            register_mock_transport(c, &id, &factory)?;
            id
        } else {
            "http_client.mock_transport".to_owned()
        };
        scope_config.remove(&Key::from("mock_response_factory"));

        // This "transport" service is decorated in the following order:
        // 1. ThrottlingHttpClient (5) -> throttles requests
        // 2. UriTemplateHttpClient (10) -> expands URI templates
        // 3. ScopingHttpClient (15) -> resolves relative URLs and applies scope configuration
        // 4. CachingHttpClient (20) -> caches responses
        // 5. RetryableHttpClient (25) -> retries requests
        // 6. TraceableHttpClient (100) -> traces requests
        //
        // when "retry_failed.base_uris" is set, RetryableHttpClient moves to 12 so that it
        // wraps ScopingHttpClient instead of being wrapped by it, see below
        c.register(&name, Some(HTTP_CLIENT_INTERFACE))?
            .set_factory("current")
            .set_arguments(php_array![php_array![Reference::new(transport_id)]])
            .add_tag("http_client.client", PhpArray::new());

        let scoping_definition =
            c.register(&format!("{name}.scoping"), Some(SCOPING_HTTP_CLIENT))?;
        scoping_definition
            .set_decorated_service(Some(&name), None, 15, InvalidBehavior::Exception)?
            .add_tag(
                "kernel.reset",
                php_array!["method" => "reset", "on_invalid" => "ignore", "on_shutdown" => "flag"],
            );

        if scope.is_null() {
            let base_uri = take(&mut scope_config, "base_uri", Value::Null);

            if base_uris.is_empty() {
                scoping_definition
                    .set_factory(php_array![SCOPING_HTTP_CLIENT, "forBaseUri"])
                    .set_arguments(php_array![
                        Reference::new(".inner"),
                        base_uri,
                        Value::Array(scope_config.clone()),
                    ]);
            } else {
                // the scope must match every URI the retryable client may rotate to, otherwise
                // the scoped options stop applying as soon as it leaves the first one
                scoping_definition
                    .set_factory(php_array![SCOPING_HTTP_CLIENT, "forBaseUris"])
                    .set_arguments(php_array![
                        Reference::new(".inner"),
                        base_uris.clone(),
                        Value::Array(scope_config.clone()),
                    ]);
            }
        } else {
            let mut scopes = PhpArray::new();
            scopes.insert(
                Key::from(string(&scope).as_str()),
                Value::Array(scope_config.clone()),
            );
            scoping_definition.set_arguments(php_array![
                Reference::new(".inner"),
                Value::Array(scopes),
                scope,
            ]);
        }

        if is_enabled(&caching_options) {
            // ScopingHttpClient applies the options of the scope, and only to the URLs in the scope
            register_caching_client(c, &classes, &caching_options, &PhpArray::new(), &name)?;
            cache_pools.push((name.clone(), cache_pool(&caching_options)));
        }

        if !rate_limiter.is_null() {
            register_throttling_client(c, &classes, &string(&rate_limiter), &name)?;
        }

        if is_enabled(&retry_options) {
            register_retryable_client(c, &classes, &retry_options, &base_uris, &name)?;
        }

        c.register(
            &format!("{name}.uri_template"),
            Some(URI_TEMPLATE_HTTP_CLIENT),
        )?
        .set_decorated_service(Some(&name), None, 10, InvalidBehavior::Exception)?
        .add_tag(
            "container.decoration_order",
            php_array!["around" => format!("{name}.scoping")],
        )
        .set_arguments(php_array![
            Reference::new(".inner"),
            Reference::with_behavior("http_client.uri_template_expander", InvalidBehavior::Null),
            default_uri_template_vars.clone(),
        ]);

        c.register_alias_for_argument(&name, HTTP_CLIENT_INTERFACE, None, None)?;

        if has_psr18 {
            let psr18 = format!("psr18.{name}");
            let definition = Definition::child("psr18.http_client");
            c.set_definition(&psr18, definition.clone())?;
            definition.replace_argument(0, Reference::new(name.as_str()))?;

            c.register_alias_for_argument(&psr18, CLIENT_INTERFACE, Some(&name), None)?;
        }

        if has_httplug {
            let httplug = format!("httplug.{name}");
            let definition = Definition::child("httplug.http_client");
            c.set_definition(&httplug, definition.clone())?;
            definition.replace_argument(0, Reference::new(name.as_str()))?;

            c.register_alias_for_argument(&httplug, HTTP_ASYNC_CLIENT, Some(&name), None)?;
        }
    }
    if classes.method_exists(TAG_AWARE_ADAPTER, "withSubNamespace") {
        separate_cached_responses(c, &cache_pools)?;
    }
    Ok(())
}

/// `registerThrottlingClient($rateLimiter, $name, $container)`.
fn register_throttling_client(
    c: &mut ContainerBuilder,
    classes: &Classes,
    rate_limiter: &str,
    name: &str,
) -> Result<()> {
    if !classes.interface_exists(LIMITER_INTERFACE) {
        return Err(Error::logic(
            "Rate limiter cannot be used within HttpClient as the RateLimiter component is not installed. Try running \"composer require symfony/rate-limiter\".",
        ));
    }

    c.register(
        &format!("{name}.throttling.limiter"),
        Some(LIMITER_INTERFACE),
    )?
    .set_factory(php_array![
        Reference::new(format!("limiter.{rate_limiter}")),
        "create"
    ]);

    c.register(&format!("{name}.throttling"), Some(THROTTLING_HTTP_CLIENT))?
        .set_decorated_service(Some(name), None, 5, InvalidBehavior::Exception)?
        .set_arguments(php_array![
            Reference::new(".inner"),
            Reference::new(format!("{name}.throttling.limiter")),
        ]);
    Ok(())
}

/// `$options['enabled']`.
fn is_enabled(options: &Value) -> bool {
    at(options, "enabled").is_truthy()
}
/// The mock transport `$container->register($id, MockHttpClient::class)`
/// of a response factory service.
fn register_mock_transport(c: &mut ContainerBuilder, id: &str, factory: &str) -> Result<()> {
    c.register(id, Some(MOCK_HTTP_CLIENT))?
        .set_arguments(php_array![Reference::new(factory)])
        .add_tag("kernel.reset", php_array!["method" => "reset"]);
    Ok(())
}

/// `registerCachingClient($options, $defaultOptions, $name, $container)`.
fn register_caching_client(
    c: &mut ContainerBuilder,
    classes: &Classes,
    options: &Value,
    default_options: &PhpArray,
    name: &str,
) -> Result<()> {
    if !classes.class_exists(CHUNK_CACHE_ITEM_NOT_FOUND) {
        return Err(Error::logic(
            "Caching cannot be enabled as version 7.4+ of the HttpClient component is required.",
        ));
    }
    let options = options.as_array().cloned().unwrap_or_default();

    let definition = c.register(&format!("{name}.caching"), Some(CACHING_HTTP_CLIENT))?;
    definition
        .set_decorated_service(Some(name), None, 20, InvalidBehavior::Exception)?
        .set_arguments(php_array![
            Reference::new(".inner"),
            Reference::new(string(get(&options, "cache_pool"))),
            Value::Array(default_options.clone()),
            get(&options, "shared").clone(),
            get(&options, "max_ttl").clone(),
        ]);

    if classes.method_exists(CACHING_HTTP_CLIENT, "setLogger") {
        definition
            .add_method_call("setLogger", php_array![Reference::new("logger")], false)?
            .add_tag("monolog.logger", php_array!["channel" => "http_client"]);
    }
    Ok(())
}

/// `registerRetryableClient($options, $name, $container)`.
fn register_retryable_client(
    c: &mut ContainerBuilder,
    classes: &Classes,
    options: &Value,
    base_uris: &PhpArray,
    name: &str,
) -> Result<()> {
    let options = options.as_array().cloned().unwrap_or_default();
    let retry_strategy = if get(&options, "retry_strategy").is_null() {
        let retry_strategy = Definition::child("http_client.abstract_retry_strategy");
        let mut codes = PhpArray::new();
        for (code, code_options) in array(&options, "http_codes").iter() {
            let methods = at(code_options, "methods");
            if methods.is_truthy() {
                codes.insert(code.clone(), methods.clone());
            } else {
                let code = match code {
                    Key::Int(i) => Value::from(*i),
                    Key::Str(s) => Value::String(s.clone()),
                };
                let _ = codes.push(code);
            }
        }

        let codes = if codes.is_empty() {
            classes
                .constant(GENERIC_RETRY_STRATEGY, "DEFAULT_RETRY_STATUS_CODES")
                .ok_or_else(|| {
                    Error::logic(format!(
                        "The class metadata of \"{GENERIC_RETRY_STRATEGY}\" must give its DEFAULT_RETRY_STATUS_CODES constant."
                    ))
                })?
        } else {
            Value::Array(codes)
        };
        retry_strategy
            .replace_argument(0, codes)?
            .replace_argument(1, get(&options, "delay").clone())?
            .replace_argument(2, get(&options, "multiplier").clone())?
            .replace_argument(3, get(&options, "max_delay").clone())?
            .replace_argument(4, get(&options, "jitter").clone())?;
        c.set_definition(&format!("{name}.retry_strategy"), retry_strategy)?;

        Value::from(Reference::new(format!("{name}.retry_strategy")))
    } else {
        Value::from(Reference::new(string(get(&options, "retry_strategy"))))
    };

    // when retrying against several URIs, the retryable client must sit outside the scoping one:
    // scoping resolves the URL and consumes the "base_uri" option, so a base URI injected below
    // it would never be applied
    let definition = c.register(&format!("{name}.retryable"), Some(RETRYABLE_HTTP_CLIENT))?;
    definition
        .set_decorated_service(
            Some(name),
            None,
            if base_uris.is_empty() { 25 } else { 12 },
            InvalidBehavior::Exception,
        )?
        .set_arguments(php_array![
            Reference::new(".inner"),
            retry_strategy,
            get(&options, "max_retries").clone(),
            Reference::new("logger"),
        ])
        .add_tag("monolog.logger", php_array!["channel" => "http_client"]);

    if !base_uris.is_empty() {
        definition
            .add_method_call(
                "withOptions",
                php_array![php_array!["base_uri" => base_uris.clone()]],
                true,
            )?
            .add_tag(
                "container.decoration_order",
                php_array!["around" => format!("{name}.scoping")],
            );
    }
    Ok(())
}
