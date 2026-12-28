//! Port of Symfony\Component\Translation\Bridge\Phrase\PhraseProviderFactory.php.
//!
//! The factory's client is a [`ConfigurableClient`]: upstream calls
//! `withOptions()` on the injected client. An error of that call is the
//! translation component's `\InvalidArgumentException` class here:
//! `create()` returns the component's errors. A `read` or `write` DSN
//! option that is not an array (`?read=x`) counts as none, and so does a
//! `format_options` that is not an array, where PHP fails on them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phrase-translation-provider PhraseProviderFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::CacheItemPoolInterface;
use psr_log::LoggerInterface;
use symfony_http_client::HttpClientInterface;
use symfony_http_client::shared::ConfigurableClient;
use symfony_translation::dumper::FileDumper;
use symfony_translation::exception::{Class, Error};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};

use crate::phrase_provider::{PhraseProvider, is_true};

const HOST: &str = "api.phrase.com";

/// `class PhraseProviderFactory extends AbstractProviderFactory`.
pub struct PhraseProviderFactory<P: CacheItemPoolInterface> {
    client: Arc<dyn ConfigurableClient>,
    logger: Arc<dyn LoggerInterface>,
    loader: Arc<dyn LoaderInterface>,
    xliff_file_dumper: Arc<dyn FileDumper>,
    cache: Arc<P>,
    default_locale: String,
}

fn entries(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    array
}

/// `self::READ_CONFIG_DEFAULT['format_options']`.
fn format_options_default() -> PhpArray {
    entries(&[("enclose_in_cdata", Value::from("1"))])
}

/// `self::READ_CONFIG_DEFAULT`.
fn read_config_default() -> PhpArray {
    entries(&[
        ("file_format", Value::from("symfony_xliff")),
        ("include_empty_translations", Value::from("1")),
        ("tags", Value::Array(PhpArray::new())),
        ("format_options", Value::Array(format_options_default())),
    ])
}

/// `self::WRITE_CONFIG_DEFAULT`.
fn write_config_default() -> PhpArray {
    entries(&[
        ("file_format", Value::from("symfony_xliff")),
        ("update_translations", Value::from("1")),
    ])
}

/// `array_merge($a, $b)`: string keys overwritten, integer keys renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in [a, b] {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let _ = merged.push(value.clone());
                }
                Key::Str(_) => {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
    }
    merged
}

/// `$dsn->getOptions()[$name] ?? []`.
fn dsn_options(dsn: &Dsn, name: &str) -> PhpArray {
    dsn.get_option(name, Value::Null)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

impl<P: CacheItemPoolInterface + 'static> PhraseProviderFactory<P> {
    /// `new PhraseProviderFactory($client, $logger, $loader,
    /// $xliffFileDumper, $cache, $defaultLocale)`.
    pub fn new(
        client: Arc<dyn ConfigurableClient>,
        logger: Arc<dyn LoggerInterface>,
        loader: Arc<dyn LoaderInterface>,
        xliff_file_dumper: Arc<dyn FileDumper>,
        cache: Arc<P>,
        default_locale: &str,
    ) -> Self {
        Self {
            client,
            logger,
            loader,
            xliff_file_dumper,
            cache,
            default_locale: default_locale.to_owned(),
        }
    }

    /// `create($dsn)`, as the factory's own provider class.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `IncompleteDsnException` for a DSN without a user (the project id)
    /// or a password (the API token), `MissingRequiredOptionException`
    /// without the `userAgent` option.
    pub fn create_phrase(&self, dsn: &Dsn) -> Result<PhraseProvider<P>, Error> {
        if dsn.get_scheme().as_bytes() != b"phrase" {
            return Err(unsupported_scheme_exception(
                dsn,
                Some("phrase"),
                &self.get_supported_schemes(),
            ));
        }

        let host = dsn.get_host().to_string_lossy().into_owned();
        let mut endpoint = if host == "default" {
            HOST.to_owned()
        } else {
            host
        };

        if let Some(port) = dsn.get_port(None) {
            endpoint.push(':');
            endpoint.push_str(&port.to_string());
        }

        let user = self.get_user(dsn)?;
        let mut authorization = b"token ".to_vec();
        authorization.extend_from_slice(self.get_password(dsn)?.as_bytes());
        let user_agent = dsn.get_required_option("userAgent")?;
        let mut options = PhpArray::new();
        options.insert(
            "base_uri",
            Value::from(format!(
                "https://{endpoint}/v2/projects/{}/",
                String::from_utf8_lossy(user.as_bytes())
            )),
        );
        options.insert(
            "headers",
            Value::Array(entries(&[
                (
                    "Authorization",
                    Value::String(PhpString::from(authorization)),
                ),
                ("User-Agent", user_agent),
            ])),
        );
        let client: Arc<dyn HttpClientInterface> =
            self.client.with_options_shared(options).map_err(|e| {
                Error::new(
                    Class::NativeInvalidArgument,
                    e.message().as_bytes().to_vec(),
                )
            })?;

        let read_config = Self::read_config_from_dsn(dsn);
        let write_config = Self::write_config_from_dsn(dsn);

        Ok(PhraseProvider::new(
            client,
            Arc::clone(&self.logger),
            Arc::clone(&self.loader),
            Arc::clone(&self.xliff_file_dumper),
            Arc::clone(&self.cache),
            &self.default_locale,
            &endpoint,
            read_config,
            write_config,
            Self::is_fallback_locale_enabled(dsn),
        ))
    }

    fn is_fallback_locale_enabled(dsn: &Dsn) -> bool {
        let options = dsn_options(dsn, "read");

        is_true(
            options
                .get(&Key::from("fallback_locale_enabled"))
                .unwrap_or(&Value::Bool(false)),
        )
    }

    fn read_config_from_dsn(dsn: &Dsn) -> PhpArray {
        let mut options = dsn_options(dsn, "read");

        // enforce empty translations when fallback locale is enabled
        if Self::is_fallback_locale_enabled(dsn) {
            options.insert("include_empty_translations", Value::from("1"));
        }

        for key in [
            "file_format",
            "tags",
            "tag",
            "fallback_locale_id",
            "fallback_locale_enabled",
        ] {
            options.remove(&Key::from(key));
        }

        let format_options = options
            .get(&Key::from("format_options"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        options.insert(
            "format_options",
            Value::Array(array_merge(&format_options_default(), &format_options)),
        );

        array_merge(&read_config_default(), &options)
    }

    fn write_config_from_dsn(dsn: &Dsn) -> PhpArray {
        let mut options = dsn_options(dsn, "write");

        for key in ["file_format", "tags", "locale_id", "file"] {
            options.remove(&Key::from(key));
        }

        array_merge(&write_config_default(), &options)
    }
}

impl<P: CacheItemPoolInterface + 'static> AbstractProviderFactory for PhraseProviderFactory<P> {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["phrase"]
    }
}

impl<P: CacheItemPoolInterface + 'static> ProviderFactoryInterface for PhraseProviderFactory<P> {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        Ok(Arc::new(self.create_phrase(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
