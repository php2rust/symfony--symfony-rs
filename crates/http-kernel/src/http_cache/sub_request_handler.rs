//! Port of Symfony\Component\HttpKernel\HttpCache\SubRequestHandler.php:
//! handles a sub-request as coming from `127.0.0.1`, a trusted proxy for
//! this request only, with the client IPs the main request trusted in its
//! forwarded headers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/SubRequestHandler.php

use std::net::IpAddr;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::ResponseHandle;
use crate::exception::Throwable;
use crate::http_kernel::HttpKernelInterface;

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `SubRequestHandler::handle($kernel, $request, $type, $catch)`.
pub fn handle(
    kernel: &dyn HttpKernelInterface,
    request: &RequestHandle,
    request_type: i64,
    catch: bool,
) -> Result<ResponseHandle, Throwable> {
    request.with_mut(as_sub_request)?;

    kernel.handle(request, request_type, catch)
}

/// The changes to the request before the kernel handles it.
fn as_sub_request(request: &mut Request) -> Result<(), Throwable> {
    let mut trusted_header_set = Request::get_trusted_header_set();

    // remove untrusted values
    let remote_addr = request.server().get("REMOTE_ADDR", Value::Null);
    let remote = remote_addr.to_php_string().unwrap_or_default();
    if !remote_addr.is_truthy() || !request.is_from_trusted_proxy().map_err(foundation)? {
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

        // a client address that isn't an IP can't be forwarded: Request would drop it and take 127.0.0.1 instead
        if remote.to_string_lossy().parse::<IpAddr>().is_err() {
            return Ok(());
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

    if (Request::HEADER_X_FORWARDED_FOR | Request::HEADER_FORWARDED) & trusted_header_set == 0 {
        trusted_header_set |= Request::HEADER_X_FORWARDED_FOR;
    }
    if Request::HEADER_X_FORWARDED_FOR & trusted_header_set != 0 {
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

    // trust 127.0.0.1 for this request and for the ones copied from it, but not globally:
    // other requests coming from 127.0.0.1, like the main one, carry headers set by the client
    request.server_mut().set(
        Request::SUB_REQUEST_TRUSTED_HEADER_SET,
        Value::Int(trusted_header_set),
    );
    Ok(())
}
