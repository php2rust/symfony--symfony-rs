//! Port of Symfony\Component\Security\Http\Firewall\ChannelListener.php:
//! switches the HTTP protocol based on the access control configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/ChannelListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use psr_log::LoggerInterface;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

use crate::access_map::AccessMapInterface;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `ChannelListener::class`.
pub const CHANNEL_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ChannelListener";

/// `class ChannelListener extends AbstractListener`.
pub struct ChannelListener {
    map: Arc<dyn AccessMapInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    http_port: i64,
    https_port: i64,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

impl ChannelListener {
    /// `new ChannelListener($map, $logger, $httpPort, $httpsPort)` (the
    /// ports default to 80 and 443).
    #[expect(clippy::similar_names, reason = "upstream's parameter names")]
    pub fn new(
        map: Arc<dyn AccessMapInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
        http_port: i64,
        https_port: i64,
    ) -> Self {
        Self {
            map,
            logger,
            http_port,
            https_port,
        }
    }

    /// `createRedirectResponse($request)`.
    fn create_redirect_response(&self, request: &mut Request) -> Result<Response, Throwable> {
        let scheme = if request.is_secure().map_err(boxed)? {
            "http"
        } else {
            "https"
        };
        let port = if scheme == "http" && self.http_port != 80 {
            format!(":{}", self.http_port)
        } else if scheme == "https" && self.https_port != 443 {
            format!(":{}", self.https_port)
        } else {
            String::new()
        };

        let qs = request
            .get_query_string()
            .map_err(boxed)?
            .map_or_else(Vec::new, |qs| [b"?".as_slice(), qs.as_bytes()].concat());

        let mut url = format!("{scheme}://").into_bytes();
        url.extend_from_slice(request.get_host().map_err(boxed)?.as_bytes());
        url.extend_from_slice(port.as_bytes());
        url.extend_from_slice(request.get_base_url().map_err(boxed)?.as_bytes());
        url.extend_from_slice(request.get_path_info().map_err(boxed)?.as_bytes());
        url.extend_from_slice(&qs);

        let response = RedirectResponse::new(PhpString::from(url), 301, Vec::<(&str, &str)>::new())
            .map_err(boxed)?;
        Ok(response.into())
    }
}

impl FirewallListenerInterface for ChannelListener {
    fn class(&self) -> &'static str {
        CHANNEL_LISTENER
    }

    /// Handles channel management.
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let (_, channel) = self.map.get_patterns(request)?;
        let secure = request.with_mut(Request::is_secure).map_err(boxed)?;

        if channel.as_deref() == Some("https") && !secure {
            if let Some(logger) = &self.logger {
                let (forwarded_proto, forwarded) = request.with(|r| {
                    (
                        r.headers().get("X-Forwarded-Proto", None),
                        r.headers().get("Forwarded", Some("")),
                    )
                });
                if forwarded_proto.is_some_and(|p| p.as_bytes() == b"https") {
                    logger.info(
                        "Redirecting to HTTPS. (\"X-Forwarded-Proto\" header is set to \"https\" - did you set \"trusted_proxies\" correctly?)",
                        Vec::new(),
                    );
                } else if forwarded
                    .is_some_and(|f| f.as_bytes().windows(11).any(|w| w == b"proto=https"))
                {
                    logger.info(
                        "Redirecting to HTTPS. (\"Forwarded\" header is set to \"proto=https\" - did you set \"trusted_proxies\" correctly?)",
                        Vec::new(),
                    );
                } else {
                    logger.info("Redirecting to HTTPS.", Vec::new());
                }
            }

            return Ok(Some(true));
        }

        if channel.as_deref() == Some("http") && secure {
            if let Some(logger) = &self.logger {
                logger.info("Redirecting to HTTP.", Vec::new());
            }

            return Ok(Some(true));
        }

        Ok(Some(false))
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();
        let response = request.with_mut(|request| self.create_redirect_response(request))?;
        event.set_response(Handle::new(response));
        Ok(())
    }
}
