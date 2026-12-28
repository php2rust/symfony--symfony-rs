//! Port of Symfony\Component\HttpClient\UriTemplateHttpClient.php: expands
//! URI templates with the `vars` option before the request.
//!
//! The vendors upstream looks for (guzzlehttp/uri-template, league/uri,
//! rize/uri-template) are not ported, so without an expander a request
//! with variables gets upstream's `LogicException`.
//!
//! Upstream: symfony/http-client UriTemplateHttpClient.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::decorator_trait::DecoratorTrait;
use crate::exception::{Exception, Result};

/// `\Closure(string $url, array $vars): string`.
pub type Expander = Arc<dyn Fn(&[u8], &PhpArray) -> Result<Vec<u8>> + Send + Sync>;

/// `UriTemplateHttpClient`.
pub struct UriTemplateHttpClient<C> {
    client: C,
    expander: Option<Expander>,
    default_vars: PhpArray,
}

fn vars_not_array() -> Exception {
    Exception::other(
        "InvalidArgumentException",
        "The \"vars\" option must be an array.",
    )
}

/// `[...$a, ...$b]`: string keys of `b` replace those of `a`, integer keys
/// are appended and renumbered.
fn spread(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

impl<C: HttpClientInterface> UriTemplateHttpClient<C> {
    /// `new UriTemplateHttpClient($client, $expander, $defaultVars)`.
    pub fn new(client: C, expander: Option<Expander>, default_vars: PhpArray) -> Self {
        Self {
            client,
            expander,
            default_vars,
        }
    }

    /// `createExpanderFromPopularVendors()`: none is installed.
    fn create_expander_from_popular_vendors() -> Result<Expander> {
        Err(Exception::other(
            "LogicException",
            "Support for URI template requires a vendor to expand the URI. Run \"composer require guzzlehttp/uri-template\" or pass your own expander \\Closure implementation.",
        ))
    }
}

impl<C: HttpClientInterface> DecoratorTrait for UriTemplateHttpClient<C> {
    type Client = C;

    fn client(&self) -> &C {
        &self.client
    }

    fn with_client(&self, client: C) -> Self {
        Self {
            client,
            expander: self.expander.clone(),
            default_vars: self.default_vars.clone(),
        }
    }
}

impl<C: HttpClientInterface> HttpClientInterface for UriTemplateHttpClient<C> {
    fn class_name(&self) -> &'static str {
        "Symfony\\Component\\HttpClient\\UriTemplateHttpClient"
    }

    fn request(&self, method: &str, url: &[u8], mut options: PhpArray) -> Result<Response> {
        let mut vars = self.default_vars.clone();

        if let Some(option) = options.remove(&Key::from("vars")) {
            let Value::Array(option) = option else {
                return Err(vars_not_array());
            };

            vars = spread(&vars, &option);
        }

        if vars.is_empty() {
            return self.client.request(method, url, options);
        }

        let expander = match &self.expander {
            Some(expander) => Arc::clone(expander),
            None => Self::create_expander_from_popular_vendors()?,
        };
        let url = expander(url, &vars)?;

        self.client.request(method, &url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.decorated_stream(responses, timeout)
    }

    fn with_options(&self, mut options: PhpArray) -> Result<Self> {
        let vars = match options.remove(&Key::from("vars")) {
            None | Some(Value::Null) => PhpArray::new(),
            Some(Value::Array(vars)) => vars,
            Some(_) => return Err(vars_not_array()),
        };

        Ok(Self {
            client: self.client.with_options(options)?,
            expander: self.expander.clone(),
            default_vars: spread(&self.default_vars, &vars),
        })
    }

    fn reset(&self) {
        self.decorated_reset();
    }

    fn shutdown(&self) {
        self.decorated_shutdown();
    }
}
