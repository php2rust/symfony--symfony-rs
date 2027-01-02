//! Port of `HttpClientBundle::configure()` and `appendCommonOptions()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client HttpClientBundle.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::definition::DefinitionConfigurator;
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, NodeBuilder};
use symfony_config::{Class, Error};
use symfony_dependency_injection::bundle_support::tree::{
    assoc, count, get, invalid_argument, isset, isset_path, offset, push, text, writable,
};

/// `(bool) $v[$key]`.
fn is_true(v: &Value, key: &str) -> bool {
    get(v, key).is_some_and(Value::is_truthy)
}

/// The default options' rate limiter and retry settings, given to each
/// scoped client that does not set its own.
fn inherit_defaults(config: Value) -> Result<Value, Error> {
    if !get(&config, "scoped_clients").is_some_and(Value::is_truthy) {
        return Ok(config);
    }
    let has_default_rate_limiter = isset_path(&config, &["default_options", "rate_limiter"]);
    let default_retry = get(&config, "default_options")
        .and_then(|o| get(o, "retry_failed"))
        .filter(|r| matches!(r, Value::Array(_)))
        .cloned();
    if !has_default_rate_limiter && default_retry.is_none() {
        return Ok(config);
    }
    let default_rate_limiter = get(&config, "default_options")
        .and_then(|o| get(o, "rate_limiter"))
        .cloned()
        .unwrap_or_default();

    let Value::Array(mut config) = config else {
        return Ok(config);
    };
    let scoped_key = Key::from("scoped_clients");
    let Some(scoped) = config.get_mut(&scoped_key) else {
        return Ok(Value::Array(config));
    };
    // foreach ($config['scoped_clients'] as &$scopedConfig): PHP warns
    // and skips the loop for a value that is not an array.
    let Value::Array(scoped) = scoped else {
        return Ok(Value::Array(config));
    };
    let keys: Vec<Key> = scoped.keys().cloned().collect();
    for key in keys {
        let Some(scoped_config) = scoped.get_mut(&key) else {
            continue;
        };
        if matches!(scoped_config, Value::String(_)) {
            let base_uri = std::mem::take(scoped_config);
            *scoped_config = Value::Array(php_array!["base_uri" => base_uri]);
        }
        if has_default_rate_limiter {
            let rate_limiter = get(scoped_config, "rate_limiter").cloned();
            if !isset(scoped_config, "rate_limiter")
                || matches!(rate_limiter, Some(Value::Bool(true)))
            {
                writable(scoped_config)?.insert("rate_limiter", default_rate_limiter.clone());
            } else if matches!(rate_limiter, Some(Value::Bool(false))) {
                writable(scoped_config)?.insert("rate_limiter", Value::Null);
            }
        }
        if let Some(Value::Array(default_retry)) = &default_retry {
            let retry = get(scoped_config, "retry_failed").cloned();
            if !isset(scoped_config, "retry_failed") || matches!(retry, Some(Value::Bool(true))) {
                writable(scoped_config)?
                    .insert("retry_failed", Value::Array(default_retry.clone()));
            } else if let Some(Value::Array(mut retry)) = retry {
                retry.union(default_retry);
                writable(scoped_config)?.insert("retry_failed", Value::Array(retry));
            }
        }
    }
    Ok(Value::Array(config))
}

/// `resolve` and `query`: a single `{key, value}` pair becomes
/// `key => value`.
fn pair(key: &'static str) -> impl Fn(Value) -> Result<Value, Error> + Send + Sync + 'static {
    move |config| {
        if !(isset(&config, key) && isset(&config, "value")) || count(&config)? > 2 {
            return Ok(config);
        }
        let k = get(&config, key).cloned().unwrap_or_default();
        let value = get(&config, "value").cloned().unwrap_or_default();
        let mut array = PhpArray::new();
        array.insert(offset(&k)?, value);
        Ok(Value::Array(array))
    }
}

/// `strtoupper($v)` for `array_map()`.
fn strtoupper(v: &Value) -> Result<Value, Error> {
    let bytes = match v {
        Value::Null => {
            symfony_deprecation_contracts::trigger_deprecation(
                b"",
                b"",
                b"strtoupper(): Passing null to parameter #1 ($string) of type string is deprecated",
            );
            Vec::new()
        }
        Value::Array(_) | Value::Object(_) => {
            return Err(Error::new(
                Class::TypeError,
                format!(
                    "strtoupper(): Argument #1 ($string) must be of type string, {} given",
                    symfony_config::php::error_type_name(v)
                ),
            ));
        }
        other => text(other),
    };
    Ok(Value::from(
        php2rs_compatibility_tools::value::PhpString::from(bytes.to_ascii_uppercase()),
    ))
}

/// `http_codes`: a list of `{code, methods}`.
fn normalize_http_codes(v: Value) -> Result<Value, Error> {
    let Value::Array(codes) = v else {
        return Ok(v);
    };
    let is_list = codes.is_list();
    let mut list = PhpArray::new();
    for (key, val) in codes.iter() {
        let numeric = match val {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(s) => {
                php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes())
            }
            _ => false,
        };
        if numeric {
            push(&mut list, Value::Array(assoc([("code", val.clone())])))?;
        } else if let Value::Array(entry) = val {
            if isset(val, "code") || isset(val, "methods") {
                let mut entry = entry.clone();
                if !is_list {
                    entry.union(&assoc([("code", key.to_value())]));
                }
                push(&mut list, Value::Array(entry))?;
            } else {
                push(
                    &mut list,
                    Value::Array(assoc([("code", key.to_value()), ("methods", val.clone())])),
                )?;
            }
        } else if let Value::String(_) = val {
            push(
                &mut list,
                Value::Array(assoc([("code", key.to_value()), ("methods", val.clone())])),
            )?;
        } else if matches!(val, Value::Bool(true) | Value::Null) {
            push(&mut list, Value::Array(assoc([("code", key.to_value())])))?;
        }
    }
    Ok(Value::Array(list))
}

/// The `caching` section.
fn caching_section() -> Result<ArrayNodeDefinition<NodeBuilder>, Error> {
    let node = NodeBuilder::new().array_node("caching", None)?;
    node.info("Caching configuration.")
        .can_be_enabled(None)?
        .add_defaults_if_not_set()
        .children()
        .string_node("cache_pool")?
        .resolves_at_compile_time(true)
        .info("The taggable cache pool to use for storing the responses.")
        .default_value(Value::from("cache.http_client"))?
        .cannot_be_empty()?
        .end()
        .boolean_node("shared")?
        .info("Indicates whether the cache is shared (public) or private.")
        .default_true()?
        .end()
        .integer_node("max_ttl")?
        .info("The maximum TTL (in seconds) allowed for cached responses.")
        .default_value(Value::Int(86400))?
        .min(1)?
        .before_normalization()
        .if_null()
        .then(|_| {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.1",
                b"Setting \"framework.http_client.default_options.caching.max_ttl\" to \"null\" is deprecated, use a positive integer instead.",
            );
            Ok(Value::Int(86400))
        })
        .end()?
        .end()
        .end();
    Ok(node)
}

/// The `retry_failed` section.
#[expect(clippy::too_many_lines, reason = "one list of options, as upstream's")]
fn retry_section() -> Result<ArrayNodeDefinition<NodeBuilder>, Error> {
    let node = NodeBuilder::new().array_node("retry_failed", None)?;
    node.can_be_enabled(None)?
        .add_defaults_if_not_set()
        .before_normalization()
        .if_array()
        .then(|v| {
            if isset(&v, "retry_strategy")
                && ["http_codes", "delay", "multiplier", "max_delay", "jitter"]
                    .iter()
                    .any(|k| isset(&v, k))
            {
                return Err(invalid_argument(
                    "The \"retry_strategy\" option cannot be used along with the \"http_codes\", \"delay\", \"multiplier\", \"max_delay\" or \"jitter\" options.",
                ));
            }
            Ok(v)
        })
        .end()?
        .validate()
        .if_true_with(|v| is_true(v, "base_uris") && !is_true(v, "enabled"))
        .then_invalid("The \"base_uris\" option requires retries to be enabled.")
        .end()?
        .children()
        .array_node("base_uris", None)?
        .info("Additional URIs to retry against, tried in turn after the base URI, one per attempt.")
        .before_normalization()
        .if_string()
        .then(|v| Ok(Value::Array(PhpArray::list([v]))))
        .end()?
        .string_prototype()?
        .cannot_be_empty()?
        .end()
        .end()
        .scalar_node("retry_strategy")?
        .resolves_at_compile_time(true)
        .default_null()?
        .info("service id to override the retry strategy.")
        .end()
        .array_node("http_codes", Some("http_code"))?
        .resolves_at_compile_time(true)
        .perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::Int, ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(normalize_http_codes)
        .end()?
        .use_attribute_as_key("code", true)
        .array_prototype()?
        // Internal hints for JSON-schema generation; they do not change processing.
        .attribute("_json_schema_accepted_types", php_array!["bool", "string"])
        .attribute("_json_schema_wraps_arrays_into", "methods")
        .children()
        .integer_node("code")?
        .end()
        .array_node("methods", Some("method"))?
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(|v| {
            let Value::Array(methods) = v else {
                return Ok(v);
            };
            let mut mapped = PhpArray::new();
            for (k, m) in methods.iter() {
                mapped.insert(k.clone(), strtoupper(m)?);
            }
            Ok(Value::Array(mapped))
        })
        .end()?
        .string_prototype()?
        .end()
        .info("A list of HTTP methods that triggers a retry for this status code. When empty, all methods are retried.")
        .end()
        .end()
        .end()
        .info("A list of HTTP status code that triggers a retry.")
        .end()
        .integer_node("max_retries")?
        .default_value(Value::Int(3))?
        .min(0)?
        .end()
        .integer_node("delay")?
        .default_value(Value::Int(1000))?
        .min(0)?
        .info("Time in ms to delay (or the initial value when multiplier is used).")
        .end()
        .float_node("multiplier")?
        .default_value(Value::Int(2))?
        .min(1)?
        .info("If greater than 1, delay will grow exponentially for each retry: delay * (multiple ^ retries).")
        .end()
        .integer_node("max_delay")?
        .default_value(Value::Int(0))?
        .min(0)?
        .info("Max time in ms that a retry should ever be delayed (0 = infinite).")
        .end()
        .float_node("jitter")?
        .default_value(Value::Float(0.1))?
        .min(0)?
        .max(1)?
        .info("Randomness in percent (between 0 and 1) to apply to the delay.")
        .end()
        .end();
    Ok(node)
}

/// An associative array node of any values.
fn map_node<P: Clone>(
    builder: &NodeBuilder<P>,
    name: &str,
    singular: &str,
    info: &str,
) -> Result<(), Error> {
    builder
        .array_node(name, Some(singular))?
        .info(info)
        .use_attribute_as_key("name", true)
        .normalize_keys(false)
        .variable_prototype()?
        .end()
        .end();
    Ok(())
}

/// `appendCommonOptions($builder)`: the options that a client and the
/// default options share.
fn append_common_options<P: Clone>(builder: &NodeBuilder<P>) -> Result<(), Error> {
    map_node(
        builder,
        "headers",
        "header",
        "Associative array: header => value(s).",
    )?;
    builder
        .integer_node("max_redirects")?
        .info("The maximum number of redirects to follow.")
        .end()
        .scalar_node("http_version")?
        .info("The default HTTP version, typically 1.1 or 2.0, leave to null for the best version.")
        .end()
        .array_node("resolve", None)?
        .info("Associative array: domain => IP.")
        .use_attribute_as_key("host", true)
        .before_normalization()
        .if_array()
        .then(pair("host"))
        .end()?
        .normalize_keys(false)
        .scalar_prototype()?
        .end()
        .end()
        .scalar_node("proxy")?
        .info("The URL of the proxy to pass requests through or null for automatic detection.")
        .end()
        .scalar_node("no_proxy")?
        .info("A comma separated list of hosts that do not require a proxy to be reached.")
        .end()
        .float_node("timeout")?
        .info("The idle timeout, defaults to the \"default_socket_timeout\" ini parameter.")
        .end()
        .float_node("max_duration")?
        .info("The maximum execution time for the request+response as a whole.")
        .end()
        .float_node("max_connect_duration")?
        .info("The maximum duration allowed for DNS + TCP + TLS connection; a value lower than or equal to 0 means unlimited.")
        .end()
        .scalar_node("bindto")?
        .info("A network interface name, IP address, a host name or a UNIX socket to bind to.")
        .end()
        .boolean_node("verify_peer")?
        .info("Indicates if the peer should be verified in a TLS context.")
        .end()
        .boolean_node("verify_host")?
        .info("Indicates if the host should exist as a certificate common name.")
        .end()
        .scalar_node("cafile")?
        .info("A certificate authority file.")
        .end()
        .scalar_node("capath")?
        .info("A directory that contains multiple certificate authority files.")
        .end()
        .scalar_node("local_cert")?
        .info("A PEM formatted certificate file.")
        .end()
        .scalar_node("local_pk")?
        .info("A private key file.")
        .end()
        .scalar_node("passphrase")?
        .info("The passphrase used to encrypt the \"local_pk\" file.")
        .end()
        .scalar_node("ciphers")?
        .info("A list of TLS ciphers separated by colons, commas or spaces (e.g. \"RC3-SHA:TLS13-AES-128-GCM-SHA256\"...).")
        .end()
        .array_node("peer_fingerprint", None)?
        .info("Associative array: hashing algorithm => hash(es).")
        .normalize_keys(false)
        .children()
        .variable_node("sha1")?
        .end()
        .variable_node("pin-sha256")?
        .end()
        .variable_node("md5")?
        .end()
        .end()
        .end()
        .scalar_node("crypto_method")?
        .info("The minimum version of TLS to accept; must be one of STREAM_CRYPTO_METHOD_TLSv*_CLIENT constants.")
        .end();
    builder
        .array_node("extra", None)?
        .info("Extra options for specific HTTP client.")
        .use_attribute_as_key("name", true)
        .normalize_keys(false)
        .variable_prototype()?
        .end()
        .end()
        .scalar_node("rate_limiter")?
        .resolves_at_compile_time(true)
        .default_null()?
        .info("Rate limiter name to use for throttling requests.")
        .end()
        .append(&caching_section()?)
        .append(&retry_section()?);
    Ok(())
}

/// The `recorder` section.
fn recorder_section<P: Clone>(children: &NodeBuilder<P>) -> Result<(), Error> {
    children
        .array_node("recorder", None)?
        .info("Record HTTP exchanges into HAR files and replay them in tests (see RecorderHttpClient).")
        .add_defaults_if_not_set()
        .treat_false_like(Value::Array(php_array!["enabled" => false]))
        .treat_true_like(Value::Array(php_array!["enabled" => true]))
        .treat_null_like(Value::Array(php_array!["enabled" => true]))
        .children()
        .boolean_node("enabled")?
        .info("Defaults to true when \"framework.test\" is enabled, to false otherwise.")
        .default_null()?
        .resolves_at_compile_time(true)
        .end()
        .scalar_node("redactor")?
        .resolves_at_compile_time(true)
        .info("Service id of a RedactorInterface; when set, \"redact\" and \"redact_except\" are ignored.")
        .default_null()?
        .end()
        .array_node("redact", None)?
        .info("Header, query-string, form and JSON field names masked in recorded files, in addition to the built-in ones.")
        .scalar_prototype()?
        .end()
        .end()
        .array_node("redact_except", None)?
        .info("Names never masked, removed from the built-in lists.")
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

/// `configure($definition)`.
pub(super) fn configure(definition: &DefinitionConfigurator) -> Result<(), Error> {
    let node = definition.root_node();
    node.can_be_disabled(None)?
        .before_normalization()
        .if_array()
        .then(inherit_defaults)
        .end()?;
    let children = node.children();
    children
        .integer_node("max_host_connections")?
        .info("The maximum number of connections to a single host.")
        .end();
    recorder_section(&children)?;
    let default_options = children.array_node("default_options", None)?.children();
    map_node(
        &default_options,
        "vars",
        "var",
        "Associative array: the default vars used to expand the templated URI.",
    )?;
    append_common_options(&default_options)?;
    children
        .scalar_node("mock_response_factory")?
        .resolves_at_compile_time(true)
        .info("`true` to always return empty 200 responses, or the id of the service to use to generate mock responses - which should be either an invokable or an iterable.")
        .end();

    let scoped = children
        .array_node("scoped_clients", Some("scoped_client"))?
        .use_attribute_as_key("name", true)
        .normalize_keys(false)
        .array_prototype()?;
    scoped
        .accept_and_wrap(&[ExprType::String], Some(b"base_uri"))?
        .validate()
        .if_true_with(|v| !isset(v, "scope") && !isset(v, "base_uri"))
        .then_invalid("Either \"scope\" or \"base_uri\" should be defined.")
        .end()?
        .validate()
        .if_true_with(|v| is_true(v, "query") && !isset(v, "base_uri"))
        .then_invalid("\"query\" applies to \"base_uri\" but no base URI is defined.")
        .end()?
        .validate()
        .if_true_with(|v| {
            get(v, "retry_failed").is_some_and(|retry| is_true(retry, "base_uris"))
                && !isset(v, "base_uri")
        })
        .then_invalid("\"retry_failed.base_uris\" lists the URIs to fall back to, so a \"base_uri\" must be defined as well.")
        .end()?;
    let options = scoped.children();
    options
        .scalar_node("scope")?
        .info("The regular expression that the request URL must match before adding the other options. When none is provided, the base URI is used instead. The regular expression should end with a \"/\", for example \"https://api\\.github\\.com/\", so that it doesn't match other hosts.")
        .cannot_be_empty()?
        .end()
        .scalar_node("base_uri")?
        .info("The URI to resolve relative URLs, following rules in RFC 3985, section 2.")
        .cannot_be_empty()?
        .end()
        .scalar_node("auth_basic")?
        .info("An HTTP Basic authentication \"username:password\".")
        .end()
        .scalar_node("auth_bearer")?
        .info("A token enabling HTTP Bearer authorization.")
        .end()
        .scalar_node("auth_ntlm")?
        .info("A \"username:password\" pair to use Microsoft NTLM authentication (requires the cURL extension).")
        .end()
        .array_node("query", None)?
        .info("Associative array of query string values merged with the base URI.")
        .use_attribute_as_key("key", true)
        .before_normalization()
        .if_array()
        .then(pair("key"))
        .end()?
        .normalize_keys(false)
        .scalar_prototype()?
        .end()
        .end();
    options
        .scalar_node("mock_response_factory")?
        .resolves_at_compile_time(true)
        .info("`true` to always return empty 200 responses, `false` to disable mocking, or the id of the service to use to generate mock responses (invokable or iterable).")
        .end();
    append_common_options(&options)?;
    Ok(())
}
