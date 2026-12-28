//! Port of Symfony\Bundle\SecurityBundle\Controller\ProtectedResourceMetadataController.php:
//! serves the
//! RFC 9728 protected resource metadata document of an `access_token` firewall,
//! which tells a client which authorization servers issue the access tokens that
//! the firewall accepts (<https://datatracker.ietf.org/doc/html/rfc9728>).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Controller/ProtectedResourceMetadataController.php

use php2rs_compatibility_tools::value::json::JSON_UNESCAPED_SLASHES;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;

use super::{boxed, not_found};

/// `ProtectedResourceMetadataController::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Controller\\ProtectedResourceMetadataController";

/// `final class ProtectedResourceMetadataController`.
#[derive(Debug, Clone)]
pub struct ProtectedResourceMetadataController {
    metadata: PhpArray,
}

impl ProtectedResourceMetadataController {
    /// `new ProtectedResourceMetadataController($metadata)`: the metadata
    /// documents, by firewall name.
    pub fn new(metadata: PhpArray) -> Self {
        Self { metadata }
    }

    /// `__invoke($request, $firewallName)`.
    ///
    /// # Errors
    ///
    /// A 404 exception when the firewall has no metadata; what reading the
    /// request throws.
    pub fn invoke(
        &self,
        request: &RequestHandle,
        firewall_name: &str,
    ) -> Result<Response, Throwable> {
        let Some(metadata) = self
            .metadata
            .get(&Key::from(firewall_name))
            .and_then(Value::as_array)
        else {
            return Err(not_found(format!(
                "No protected resource metadata is configured for the \"{firewall_name}\" firewall."
            )));
        };

        // the document is public, so clients that run in a browser can read it from any origin
        if request
            .with_mut(|r| r.is_method("OPTIONS"))
            .map_err(boxed)?
        {
            let headers = ResponseHeaderBag::new([
                ("Access-Control-Allow-Origin", "*"),
                ("Access-Control-Allow-Methods", "GET"),
                ("Access-Control-Allow-Headers", "*"),
            ])
            .map_err(boxed)?;
            return Response::new(None::<&str>, Response::HTTP_NO_CONTENT, headers).map_err(boxed);
        }

        // the "resource" identifier is REQUIRED by RFC 9728, Section 2; when the firewall
        // does not pin one, the resource is the origin this document is being served from,
        // and a path is resolved against that origin
        let resource = match metadata.get(&Key::from("resource")) {
            None | Some(Value::Null) => Value::String(
                request
                    .with_mut(symfony_http_foundation::request::Request::get_scheme_and_http_host)
                    .map_err(boxed)?,
            ),
            Some(Value::String(path)) if path.as_bytes().starts_with(b"/") => Value::String(
                request
                    .with_mut(|r| r.get_uri_for_path(path.as_bytes()))
                    .map_err(boxed)?,
            ),
            Some(resource) => resource.clone(),
        };
        let mut document = PhpArray::new();
        document.insert("resource", resource);
        for (key, value) in metadata {
            if !document.contains_key(key) {
                document.insert(key.clone(), value.clone());
            }
        }

        // every other discovery document is served with plain slashes, and RFC 9728,
        // Section 3.3 has the consumer compare the "resource" value character by character
        let mut response = JsonResponse::new(
            Value::Array(document),
            Response::HTTP_OK,
            [("Access-Control-Allow-Origin", "*")],
            false,
        )
        .map_err(boxed)?;
        response
            .set_encoding_options(JsonResponse::DEFAULT_ENCODING_OPTIONS | JSON_UNESCAPED_SLASHES)
            .map_err(boxed)?;
        Ok(response.into())
    }
}
