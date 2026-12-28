//! Port of Symfony\Component\Translation\Bridge\PoEditor\PoEditorHttpClient.php.
//!
//! A body that is not an array is left as it is: upstream's `array +
//! string` is a `\TypeError`, and the provider always gives an array.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/po-editor-translation-provider PoEditorHttpClient.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::decorator_trait::DecoratorTrait;
use symfony_http_client::shared::DynClient;
use symfony_http_client::{
    Exception, HttpClientInterface, Response, ResponseStream, ScopingHttpClient,
};

/// `PoEditorHttpClient::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorHttpClient";

const CREDENTIALS: &str = "poeditor_credentials";

/// `final class PoEditorHttpClient implements HttpClientInterface`: puts
/// the credentials in the body of each `POST` request.
pub struct PoEditorHttpClient<C> {
    client: C,
}

impl<C: HttpClientInterface> PoEditorHttpClient<C> {
    /// `new PoEditorHttpClient($client)`.
    pub const fn new(client: C) -> Self {
        Self { client }
    }
}

impl PoEditorHttpClient<DynClient> {
    /// `PoEditorHttpClient::create($client, $baseUri, $apiToken,
    /// $projectId)`: a client scoped to the base URI, so that a request to
    /// another URL does not get the credentials.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a base URI that does not parse or
    /// resolve.
    pub fn create(
        client: Arc<dyn HttpClientInterface>,
        base_uri: &str,
        api_token: &[u8],
        project_id: &[u8],
    ) -> Result<ScopingHttpClient<Self>, Exception> {
        let mut credentials = PhpArray::new();
        credentials.insert("api_token", Value::string(api_token.to_vec()));
        credentials.insert("id", Value::string(project_id.to_vec()));
        let mut options = PhpArray::new();
        options.insert(CREDENTIALS, Value::Array(credentials));

        ScopingHttpClient::for_base_uri(Self::new(DynClient(client)), base_uri, options, None)
    }
}

impl<C: HttpClientInterface> DecoratorTrait for PoEditorHttpClient<C> {
    type Client = C;

    fn client(&self) -> &C {
        &self.client
    }

    fn with_client(&self, client: C) -> Self {
        Self { client }
    }
}

impl<C: HttpClientInterface> HttpClientInterface for PoEditorHttpClient<C> {
    fn request(
        &self,
        method: &str,
        url: &[u8],
        mut options: PhpArray,
    ) -> Result<Response, Exception> {
        if let Some(Value::Array(credentials)) = options.get(&Key::from(CREDENTIALS)).cloned() {
            if method == "POST"
                && let Some(Value::Array(body)) = options.get(&Key::from("body"))
            {
                let mut merged = credentials;
                merged.union(body);
                options.insert("body", Value::Array(merged));
            }
            options.remove(&Key::from(CREDENTIALS));
        }

        self.decorated_request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.decorated_stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        self.decorated_with_options(options)
    }

    fn class_name(&self) -> &str {
        CLASS
    }

    fn reset(&self) {
        self.decorated_reset();
    }

    fn shutdown(&self) {
        self.decorated_shutdown();
    }
}
