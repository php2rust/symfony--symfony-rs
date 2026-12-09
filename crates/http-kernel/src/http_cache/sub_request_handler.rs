//! Port of Symfony\Component\HttpKernel\HttpCache\SubRequestHandler.php:
//! handles a sub-request as coming from `127.0.0.1`, a trusted proxy, with
//! the client IPs the main request trusted in its forwarded headers, and
//! restores the trusted proxies afterwards.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/SubRequestHandler.php

use std::sync::Arc;

use php_value::{PhpString, Value};
use symfony_http_foundation::ip_utils;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::ResponseHandle;
use crate::exception::Throwable;
use crate::http_kernel::HttpKernelInterface;

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `Request::setTrustedProxies($proxies, $set)` when dropped: the
/// `finally` that restores the global state.
struct Restore {
    proxies: Vec<PhpString>,
    header_set: i64,
}

impl Drop for Restore {
    fn drop(&mut self) {
        // The saved proxies were valid when they were set.
        let _ = Request::set_trusted_proxies(self.proxies.clone(), self.header_set);
    }
}

fn check_ip(ip: &[u8], proxies: &[PhpString]) -> Result<bool, Throwable> {
    let proxies: Vec<String> = proxies
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let proxies: Vec<&str> = proxies.iter().map(String::as_str).collect();
    ip_utils::check_ip(&String::from_utf8_lossy(ip), &proxies).map_err(foundation)
}

/// `SubRequestHandler::handle($kernel, $request, $type, $catch)`.
pub fn handle(
    kernel: &dyn HttpKernelInterface,
    request: &RequestHandle,
    request_type: i64,
    catch: bool,
) -> Result<ResponseHandle, Throwable> {
    // save global state related to trusted headers and proxies
    let trusted_proxies = Request::get_trusted_proxies();
    let trusted_header_set = Request::get_trusted_header_set();

    request.with_mut(|request| -> Result<(), Throwable> {
        // remove untrusted values
        let remote_addr = request.server().get("REMOTE_ADDR", Value::Null);
        let remote = remote_addr.to_php_string().unwrap_or_default();
        if !remote_addr.is_truthy() || !check_ip(remote.as_bytes(), &trusted_proxies)? {
            let trusted_headers = [
                ("FORWARDED", Request::HEADER_FORWARDED),
                ("X_FORWARDED_FOR", Request::HEADER_X_FORWARDED_FOR),
                ("X_FORWARDED_HOST", Request::HEADER_X_FORWARDED_HOST),
                ("X_FORWARDED_PROTO", Request::HEADER_X_FORWARDED_PROTO),
                ("X_FORWARDED_PORT", Request::HEADER_X_FORWARDED_PORT),
                ("X_FORWARDED_PREFIX", Request::HEADER_X_FORWARDED_PREFIX),
            ];
            for (name, header) in trusted_headers {
                if trusted_header_set & header != 0 {
                    request.headers_mut().remove(name);
                    request.server_mut().remove(&format!("HTTP_{name}"));
                }
            }
        }

        // compute trusted values, taking any trusted proxies into account
        let mut trusted_ips: Vec<PhpString> = Vec::new();
        let mut trusted_values: Vec<String> = Vec::new();
        let mut last_ip: Option<PhpString> = None;
        for ip in request
            .get_client_ips()
            .map_err(foundation)?
            .into_iter()
            .rev()
        {
            let ip = ip.unwrap_or_default();
            trusted_values.push(format!("for=\"{}\"", ip.to_string_lossy()));
            trusted_ips.push(ip.clone());
            last_ip = Some(ip);
        }
        // `$ip !== $remoteAddr`: the last client IP (a string), against the
        // server value as it is.
        let differs = match (&last_ip, &remote_addr) {
            (Some(ip), Value::String(remote)) => ip != remote,
            _ => true,
        };
        if differs {
            trusted_values.push(format!("for=\"{}\"", remote.to_string_lossy()));
            trusted_ips.push(remote);
        }

        // set trusted values, reusing as much as possible the global trusted settings
        let join_ips = |ips: &[PhpString]| {
            ips.iter()
                .map(|ip| ip.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if Request::HEADER_FORWARDED & trusted_header_set != 0 {
            let host = request.get_http_host().map_err(foundation)?;
            let scheme = request.get_scheme().map_err(foundation)?;
            if let Some(first) = trusted_values.first_mut() {
                *first = format!("{first};host=\"{}\";proto={scheme}", host.to_string_lossy());
            }
            let v = trusted_values.join(", ");
            request
                .headers_mut()
                .set(b"Forwarded", v.as_str(), true)
                .map_err(foundation)?;
            request
                .server_mut()
                .set("HTTP_FORWARDED", Value::from(v.as_str()));
        }

        let x_forwarded_for = Request::HEADER_X_FORWARDED_FOR & trusted_header_set != 0;
        if !x_forwarded_for && Request::HEADER_FORWARDED & trusted_header_set == 0 {
            Request::set_trusted_proxies(
                trusted_proxies.clone(),
                trusted_header_set | Request::HEADER_X_FORWARDED_FOR,
            )
            .map_err(foundation)?;
        }
        if x_forwarded_for || Request::HEADER_FORWARDED & trusted_header_set == 0 {
            let v = join_ips(&trusted_ips);
            request
                .headers_mut()
                .set(b"X-Forwarded-For", v.as_str(), true)
                .map_err(foundation)?;
            request
                .server_mut()
                .set("HTTP_X_FORWARDED_FOR", Value::from(v.as_str()));
        }

        // fix the client IP address by setting it to 127.0.0.1,
        // which is the core responsibility of this method
        request
            .server_mut()
            .set("REMOTE_ADDR", Value::from("127.0.0.1"));
        Ok(())
    })?;

    let _restore = Restore {
        proxies: trusted_proxies.clone(),
        header_set: trusted_header_set,
    };

    // ensure 127.0.0.1 is set as trusted proxy
    if !check_ip(b"127.0.0.1", &trusted_proxies)? {
        let mut proxies = trusted_proxies;
        proxies.push(PhpString::from("127.0.0.1"));
        Request::set_trusted_proxies(proxies, Request::get_trusted_header_set())
            .map_err(foundation)?;
    }

    kernel.handle(request, request_type, catch)
}
