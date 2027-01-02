//! Port of Symfony\Component\HttpClient\NoPrivateNetworkHttpClient.php: a
//! decorator that blocks requests to private networks by default. Behind an
//! HTTP proxy, the proxy resolves the hosts of the requests itself, so it
//! must block private destinations on its own.
//!
//! Host names are checked by the decorated client, which calls
//! `extra.pre_connect` with each address before it connects to it.
//! `STREAM_PF_INET6` is defined, as in PHP with IPv6.
//!
//! Upstream: symfony/http-client NoPrivateNetworkHttpClient.php

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::filter::{
    FILTER_FLAG_IPV4, FILTER_FLAG_IPV6, FILTER_FLAG_NO_PRIV_RANGE, FILTER_FLAG_NO_RES_RANGE,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, numeric};
use symfony_http_foundation::ip_utils::{self, PRIVATE_SUBNETS};

use crate::async_decorator_trait;
use crate::callback::{self, Callback};
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::http_client_trait::{HttpClientTrait, pre_connect_option};
use crate::internal::filter_ip;
use crate::internal::follow_redirects_trait::{OnRedirect, edit_extra, follow_redirects, prepare};

const CLASS: &str = "Symfony\\Component\\HttpClient\\NoPrivateNetworkHttpClient";

/// `NoPrivateNetworkHttpClient`.
pub struct NoPrivateNetworkHttpClient<C> {
    default_options: PhpArray,
    configured_options: PhpArray,
    no_auth_options: OnceLock<PhpArray>,
    client: Arc<C>,
    subnets: Option<Vec<String>>,
    allow_list: Vec<String>,
    ip_flags: i64,
    trait_: HttpClientTrait,
}

/// The IP settings a request's checks use.
#[derive(Clone)]
struct Rules {
    subnets: Option<Vec<String>>,
    allow_list: Vec<String>,
    ip_flags: i64,
}

impl<C: HttpClientInterface + 'static> NoPrivateNetworkHttpClient<C> {
    /// `new NoPrivateNetworkHttpClient($client, $subnets, $allowList)`:
    /// `subnets` in CIDR notation are the private ones (the standard
    /// private subnets when `None`); `allow_list` are IPs or subnets
    /// allowed even when they would otherwise match.
    pub fn new(client: C, subnets: Option<&[&str]>, allow_list: &[&str]) -> Self {
        let ip_flags = match subnets {
            None => FILTER_FLAG_IPV4 | FILTER_FLAG_IPV6,
            Some(subnets) => subnets
                .iter()
                .fold(0, |flags, subnet| flags | family(subnet)),
        };

        let mut subnets: Option<Vec<String>> =
            subnets.map(|s| s.iter().map(|&s| s.to_owned()).collect());

        if FILTER_FLAG_IPV6 == ip_flags {
            // Block IPv4-mapped addresses too, since they reach IPv4 hosts
            subnets
                .get_or_insert_default()
                .push("::ffff:0:0/96".to_owned());
        }

        Self {
            default_options: symfony_http_client_contracts::options_defaults(),
            configured_options: PhpArray::new(),
            no_auth_options: OnceLock::new(),
            client: Arc::new(client),
            subnets,
            allow_list: allow_list.iter().map(|&s| s.to_owned()).collect(),
            ip_flags,
            trait_: HttpClientTrait::new(CLASS),
        }
    }

    /// The wrapped client.
    pub fn client(&self) -> &C {
        &self.client
    }
}

/// `str_contains($subnet, ':') ? FILTER_FLAG_IPV6 : FILTER_FLAG_IPV4`.
fn family(subnet: &str) -> i64 {
    if subnet.contains(':') {
        FILTER_FLAG_IPV6
    } else {
        FILTER_FLAG_IPV4
    }
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `false !== filter_var($ip, FILTER_VALIDATE_IP, $flags)`.
fn is_valid_ip(ip: &[u8], flags: i64) -> bool {
    filter_ip::validate_ip(ip, flags)
}

/// `IpUtils::checkIp($ip, $subnets)`; what it throws is thrown.
fn check_ip(ip: &[u8], subnets: &[&str]) -> Result<bool> {
    ip_utils::check_ip(&String::from_utf8_lossy(ip), subnets)
        .map_err(|e| Exception::other(e.class().name(), e.message().clone()))
}

/// The address of an IPv6 literal, or `host` itself. The zone identifier
/// isn't part of the address that transports connect to.
fn without_zone(host: &[u8]) -> &[u8] {
    if host.first() != Some(&b'[') {
        return host;
    }
    let literal = host.get(1..host.len() - 1).unwrap_or_default();
    let end = literal
        .iter()
        .position(|&b| b == b'%')
        .unwrap_or(literal.len());
    &literal[..end]
}

/// `ipCheck($ip, $subnets, $allowList, $ipFlags, $host, $url)`.
fn ip_check(ip: &[u8], rules: &Rules, host: Option<&[u8]>, url: &[u8]) -> Result<()> {
    let mut ip_flags = rules.ip_flags;
    if rules.subnets.is_none() {
        // Quick check, but not reliable enough, see https://github.com/php/php-src/issues/16944
        ip_flags |= FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE;
    }

    let subnets: Vec<&str> = match &rules.subnets {
        Some(subnets) => subnets.iter().map(String::as_str).collect(),
        None => PRIVATE_SUBNETS.to_vec(),
    };
    if is_valid_ip(ip, ip_flags) && !check_ip(ip, &subnets)? {
        return Ok(());
    }

    if !rules.allow_list.is_empty() && is_valid_ip(ip, 0) {
        let allow_list: Vec<&str> = rules.allow_list.iter().map(String::as_str).collect();
        if check_ip(ip, &allow_list)? {
            return Ok(());
        }
    }

    let (kind, host) = match host {
        Some(host) => ("Host", host),
        None => ("IP", ip),
    };

    Err(Exception::new(
        Kind::BlockedHost,
        [
            kind.as_bytes(),
            b" \"",
            host,
            b"\" is blocked for \"",
            url,
            b"\".",
        ]
        .concat(),
    ))
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for NoPrivateNetworkHttpClient<C> {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let mut prepared = prepare(
            &self.trait_,
            method,
            url,
            &options,
            &self.default_options,
            &self.configured_options,
            &["headers", "normalized_headers", "body", "max_redirects"],
        )?;

        let rules = Rules {
            subnets: self.subnets.clone(),
            allow_list: self.allow_list.clone(),
            ip_flags: self.ip_flags,
        };

        // Host names are checked when the decorated client calls "pre_connect"
        let check_host: OnRedirect = {
            let rules = rules.clone();
            Arc::new(move |host: &[u8], url: &[u8], _options: &mut PhpArray| {
                let ip = without_zone(host);
                if is_valid_ip(ip, 0) {
                    ip_check(ip, &rules, Some(host), url)?;
                }

                Ok(())
            })
        };

        check_host(&prepared.host, &prepared.url, &mut prepared.options)?;

        // Clients that support the "pre_connect" option call it with the IP of the host, and with the IP of the proxy if any, before they connect
        let previous_pre_connect = pre_connect_option(&prepared.options);
        let pre_connect = {
            let rules = rules.clone();
            Callback::object(move |arguments: &[Value]| {
                let argument = |i: usize| {
                    arguments
                        .get(i)
                        .and_then(Value::to_php_string)
                        .unwrap_or_default()
                };
                let (ip, host, url) = (argument(0), argument(1), argument(3));
                ip_check(ip.as_bytes(), &rules, Some(host.as_bytes()), url.as_bytes())?;

                if let Some(pre_connect) = &previous_pre_connect {
                    callback::call(pre_connect, arguments)?;
                }

                Ok(Value::Null)
            })
        };
        let max_redirects = numeric::int_cast(&get(&prepared.options, "max_redirects"));
        edit_extra(&mut prepared.options, |extra| {
            extra.insert("pre_connect", pre_connect);
            if 0 < max_redirects {
                // Transports that support "pre_connect" follow redirects when they can check each connection, other clients return them to be followed here
                extra.insert("pre_connect_max_redirects", Value::Int(max_redirects));
            }
        });

        let on_progress = get(&prepared.options, "on_progress");
        let last_primary_ip = Mutex::new(Vec::<u8>::new());
        prepared.options.insert(
            "on_progress",
            Callback::object(move |arguments: &[Value]| {
                let info = match arguments.get(2) {
                    Some(Value::Array(info)) => info.clone(),
                    _ => PhpArray::new(),
                };
                if let Value::String(primary_ip) = get(&info, "primary_ip") {
                    let primary_ip = primary_ip.as_bytes();
                    let mut last = last_primary_ip
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    if !primary_ip.is_empty() && primary_ip != last.as_slice() {
                        let url = get(&info, "url").to_php_string().unwrap_or_default();
                        ip_check(primary_ip, &rules, None, url.as_bytes())?;
                        *last = primary_ip.to_vec();
                    }
                }

                if !on_progress.is_null() {
                    callback::call(&on_progress, arguments)?;
                }

                Ok(Value::Null)
            }),
        );

        Ok(follow_redirects(
            Arc::clone(&self.client),
            method,
            prepared,
            check_host,
            &self.no_auth_options,
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options.clone())?),
            configured_options: {
                let mut configured = options.clone();
                configured.union(&self.configured_options);
                configured
            },
            no_auth_options: OnceLock::new(),
            default_options: self
                .trait_
                .with_options(options, &self.default_options, false)?,
            subnets: self.subnets.clone(),
            allow_list: self.allow_list.clone(),
            ip_flags: self.ip_flags,
            trait_: self.trait_.clone(),
        })
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }
}
