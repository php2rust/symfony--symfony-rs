//! Port of Symfony\Component\Security\Http\AccessToken\Cas\Cas2Handler.php:
//! the user of a CAS 2 service ticket, from the CAS server's
//! `serviceValidate` answer.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Cas/Cas2Handler.php

use std::sync::Arc;

use php2rs_compatibility_tools::dom::{Document, LoadOptions, NodeId, NodeType, load_xml};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::exception::Exception as HttpClientException;
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::access_token::AccessTokenHandlerInterface;
use crate::authenticator::passport::badge::UserBadge;

/// `final class Cas2Handler`.
pub struct Cas2Handler {
    request_stack: RequestStack,
    validation_url: String,
    prefix: String,
    client: Arc<dyn HttpClientInterface>,
}

/// What the HTTP client threw, passed on as it is.
pub(crate) fn client_error(e: &HttpClientException) -> Error {
    Error::thrown(Thrown::new(e.class(), e.message().clone(), e.code()))
}

/// What a failed validation request gives: no message and no previous
/// exception that shows the ticket of the URL.
fn validation_error(e: &HttpClientException) -> Error {
    if e.is_a("Symfony\\Contracts\\HttpClient\\Exception\\HttpExceptionInterface") {
        let status_code = e
            .response()
            .and_then(|response| response.get_status_code().ok())
            .unwrap_or_else(|| e.code());
        return authentication(format!(
            "The CAS validation request failed with the HTTP status code {status_code}."
        ));
    }
    if e.is_a("Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface") {
        return authentication("The CAS validation request failed.");
    }
    client_error(e)
}

/// What the request threw (`SuspiciousOperationException`, ...), passed on
/// as it is.
fn request_error(e: &HttpError) -> Error {
    Error::thrown(Thrown::new(e.class().name(), e.message().clone(), e.code()))
}

fn authentication(message: impl Into<String>) -> Error {
    Error::new(Class::Authentication, message)
}

impl Cas2Handler {
    /// `new Cas2Handler($requestStack, $validationUrl, $prefix, $client)`.
    /// PHP's `$prefix` default is `'cas'`. Without a client PHP creates one
    /// with `HttpClient::create()`: here the caller gives it.
    pub fn new(
        request_stack: RequestStack,
        validation_url: &str,
        prefix: &str,
        client: Arc<dyn HttpClientInterface>,
    ) -> Self {
        Self {
            request_stack,
            validation_url: validation_url.to_owned(),
            prefix: prefix.to_owned(),
            client,
        }
    }

    /// `getValidationUrl($accessToken)`.
    fn get_validation_url(&self, access_token: &str) -> Result<Vec<u8>, Error> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Err(Error::php(
                "LogicException",
                "Request should exist so it can be processed for error.",
            ));
        };

        request.with_mut(|request: &mut Request| {
            let mut query = request.query().all().clone();
            if query.get(&"ticket".into()).is_none_or(|v| matches!(v, Value::Null)) {
                return Err(authentication("No ticket found in request."));
            }
            query.remove(&"ticket".into());
            let query_string = if query.is_empty() {
                Vec::new()
            } else {
                let mut q = b"?".to_vec();
                q.extend(php2rs_compatibility_tools::value::url::http_build_query(&query, b"&").unwrap_or_default());
                q
            };

            if Request::get_trusted_hosts().is_empty() {
                return Err(Error::php(
                    "LogicException",
                    "CAS authentication requires trusted hosts to be configured to prevent host header injection; configure the \"framework.trusted_hosts\" option or call \"Request::setTrustedHosts()\".",
                ));
            }

            let mut service = request
                .get_scheme_and_http_host()
                .map_err(|e| request_error(&e))?
                .as_bytes()
                .to_vec();
            service.extend_from_slice(
                request
                    .get_base_url()
                    .map_err(|e| request_error(&e))?
                    .as_bytes(),
            );
            service.extend_from_slice(
                request
                    .get_path_info()
                    .map_err(|e| request_error(&e))?
                    .as_bytes(),
            );
            service.extend(query_string);

            let mut url = self.validation_url.as_bytes().to_vec();
            url.extend_from_slice(b"?ticket=");
            url.extend(php2rs_compatibility_tools::value::url::urlencode(access_token.as_bytes()));
            url.extend_from_slice(b"&service=");
            url.extend(php2rs_compatibility_tools::value::url::urlencode(&service));
            Ok(url)
        })
    }

    /// The children of `parent` that `SimpleXML`'s `$parent->{$name}` reads
    /// with the handler's namespace prefix: elements of that prefix and
    /// local name.
    fn children<'d>(
        &self,
        document: &'d Document,
        parent: NodeId,
        name: &'d str,
    ) -> impl Iterator<Item = NodeId> + 'd {
        let prefix = self.prefix.clone();
        document
            .children(parent)
            .iter()
            .copied()
            .filter(move |&id| {
                document.node_type(id) == NodeType::Element
                    && document.prefix(id) == Some(prefix.as_str())
                    && document.local_name(id) == Some(name)
            })
    }
}

/// `(string) $element`: the element's own text and CDATA nodes.
fn string_of(document: &Document, element: NodeId) -> String {
    document
        .children(element)
        .iter()
        .filter(|&&id| matches!(document.node_type(id), NodeType::Text | NodeType::CData))
        .filter_map(|&id| document.node_value(id))
        .collect()
}

/// PHP's `trim()`.
fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

impl AccessTokenHandlerInterface for Cas2Handler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        let url = self.get_validation_url(access_token)?;
        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));
        let content: PhpString = self
            .client
            .request("GET", &url, options)
            .and_then(|response| response.get_content(true))
            .map_err(|e| validation_error(&e))?;

        // `new \SimpleXMLElement($content, 0, false, $this->prefix, true)`.
        let document = load_xml(content.as_bytes(), LoadOptions::default())
            .ok()
            .and_then(|loaded| loaded.document)
            .ok_or_else(|| Error::php("Exception", "String could not be parsed as XML"))?;
        let Some(root) = document.document_element() else {
            return Err(Error::php("Exception", "String could not be parsed as XML"));
        };

        if let Some(success) = self
            .children(&document, root, "authenticationSuccess")
            .next()
        {
            let user = self
                .children(&document, success, "user")
                .next()
                .map_or_default(|user| string_of(&document, user));
            return UserBadge::new(&user, None, None, None);
        }

        if let Some(failure) = self
            .children(&document, root, "authenticationFailure")
            .next()
        {
            return Err(authentication(format!(
                "CAS Authentication Failure: {}",
                trim(&string_of(&document, failure))
            )));
        }

        Err(authentication("Invalid CAS response."))
    }
}
