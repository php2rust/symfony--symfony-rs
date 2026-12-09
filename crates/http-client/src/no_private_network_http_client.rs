//! Port of Symfony\Component\HttpClient\NoPrivateNetworkHttpClient.php: a
//! decorator that blocks requests to private networks by default.
//!
//! PHP's `$dnsCache` is an `\ArrayObject` that a clone shares; here it is
//! an `Arc`. `gethostbynamel()` and `dns_get_record($host, DNS_AAAA)` are
//! the IPv4 and IPv6 addresses the native client's resolver finds (the
//! hosts of `native_http_client::with_mocked_hosts()` when some are
//! mocked, as the PHPUnit bridge's `DnsMock` does); `STREAM_PF_INET6` is
//! defined.
//!
//! Upstream: symfony/http-client NoPrivateNetworkHttpClient.php

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::filter::{
    FILTER_FLAG_IPV4, FILTER_FLAG_IPV6, FILTER_FLAG_NO_PRIV_RANGE, FILTER_FLAG_NO_RES_RANGE,
};
use php_value::{Key, PhpArray, Value};
use symfony_http_foundation::ip_utils::{self, PRIVATE_SUBNETS};

use crate::callback::{self, Callback};
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::HttpClientTrait;
use crate::internal::filter_ip;
use crate::internal::follow_redirects_trait::{OnRedirect, follow_redirects};
use crate::{async_decorator_trait, native_http_client};

const CLASS: &str = "Symfony\\Component\\HttpClient\\NoPrivateNetworkHttpClient";

/// `NoPrivateNetworkHttpClient`.
pub struct NoPrivateNetworkHttpClient<C> {
    default_options: PhpArray,
    client: Arc<C>,
    subnets: Option<Vec<String>>,
    allow_list: Vec<String>,
    ip_flags: i64,
    dns_cache: Arc<Mutex<HashMap<Vec<u8>, Vec<u8>>>>,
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
        let mut ip_flags = match subnets {
            None => FILTER_FLAG_IPV4 | FILTER_FLAG_IPV6,
            Some(subnets) => subnets
                .iter()
                .fold(0, |flags, subnet| flags | family(subnet)),
        };

        for allowed in allow_list {
            ip_flags |= family(allowed);
        }

        Self {
            default_options: symfony_http_client_contracts::options_defaults(),
            client: Arc::new(client),
            subnets: subnets.map(|s| s.iter().map(|&s| s.to_owned()).collect()),
            allow_list: allow_list.iter().map(|&s| s.to_owned()).collect(),
            ip_flags,
            dns_cache: Arc::default(),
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

/// `$options['resolve'][$host] ?? null`.
fn resolved(options: &PhpArray, host: &[u8]) -> Option<Vec<u8>> {
    match get(options, "resolve") {
        Value::Array(resolve) => resolve
            .get(&Key::from(php_value::PhpString::from(host)))
            .filter(|ip| !ip.is_null())
            .map(|ip| ip.to_php_string().unwrap_or_default().as_bytes().to_vec()),
        _ => None,
    }
}

/// `$options['resolve'][$host] = $ip`.
fn set_resolved(options: &mut PhpArray, host: &[u8], ip: &[u8]) {
    let mut resolve = match get(options, "resolve") {
        Value::Array(resolve) => resolve,
        _ => PhpArray::new(),
    };
    resolve.insert(php_value::PhpString::from(host), Value::String(ip.into()));
    options.insert("resolve", Value::Array(resolve));
}

/// `dnsResolve($dnsCache, $host, $ipFlags, $options)`: the IP to check for
/// `host`, or `host` itself when none was found.
fn dns_resolve(
    dns_cache: &Mutex<HashMap<Vec<u8>, Vec<u8>>>,
    host: &[u8],
    ip_flags: i64,
    options: &mut PhpArray,
) -> Vec<u8> {
    let trimmed = trim_brackets(host);
    if is_valid_ip(trimmed, 0) {
        return trimmed.to_vec();
    }
    if let Some(ip) = resolved(options, host).filter(|ip| !ip.is_empty() && b"0" != ip.as_slice()) {
        return ip;
    }

    let mut cache = dns_cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(ip) = cache.get(host) {
        return ip.clone();
    }

    let name = String::from_utf8_lossy(host);
    let addresses = native_http_client::lookup(&name);

    let v4 = addresses.iter().find(|ip| ip.is_ipv4());
    if 0 != FILTER_FLAG_IPV4 & ip_flags
        && let Some(ip) = v4
    {
        let ip = ip.to_string().into_bytes();
        set_resolved(options, host, &ip);
        cache.insert(host.to_vec(), ip.clone());
        return ip;
    }

    if 0 == FILTER_FLAG_IPV6 & ip_flags {
        return host.to_vec();
    }

    let ip = match addresses.iter().find(|ip| ip.is_ipv6()) {
        Some(ip) => ip.to_string().into_bytes(),
        None if b"localhost" == host || b"localhost." == host => {
            IpAddr::from(std::net::Ipv6Addr::LOCALHOST)
                .to_string()
                .into_bytes()
        }
        None => return host.to_vec(),
    };

    set_resolved(options, host, &ip);
    cache.insert(host.to_vec(), ip.clone());
    ip
}

/// `trim($host, '[]')`.
fn trim_brackets(host: &[u8]) -> &[u8] {
    let start = host
        .iter()
        .position(|b| !b"[]".contains(b))
        .unwrap_or(host.len());
    let end = host
        .iter()
        .rposition(|b| !b"[]".contains(b))
        .map_or(start, |i| i + 1);
    &host[start..end]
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

    Err(Exception::transport(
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
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let (url, mut options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            options,
            &self.default_options,
            true,
        )?;
        let url = url.unwrap_or_default();

        let authority = url.authority.clone().unwrap_or_default();
        let host = php_value::url::parse_url(&authority)
            .and_then(|parts| parts.host)
            .unwrap_or_default();
        let url = url.implode();

        let dns_cache = Arc::clone(&self.dns_cache);
        let rules = Rules {
            subnets: self.subnets.clone(),
            allow_list: self.allow_list.clone(),
            ip_flags: self.ip_flags,
        };

        let check_host: OnRedirect = {
            let rules = rules.clone();
            Arc::new(move |host: &[u8], url: &[u8], options: &mut PhpArray| {
                let ip = dns_resolve(&dns_cache, host, rules.ip_flags, options);
                ip_check(&ip, &rules, Some(host), url)
            })
        };

        check_host(&host, &url, &mut options)?;

        let on_progress = get(&options, "on_progress");
        let last_primary_ip = Mutex::new(Vec::<u8>::new());
        options.insert(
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

        let client = Arc::clone(&self.client) as Arc<dyn HttpClientInterface>;
        Ok(follow_redirects(
            client, method, &url, &host, options, check_host,
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        async_decorator_trait::stream(responses, timeout, CLASS)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options.clone())?),
            default_options: self.trait_.merge_default_options(
                options,
                &self.default_options,
                false,
            )?,
            subnets: self.subnets.clone(),
            allow_list: self.allow_list.clone(),
            ip_flags: self.ip_flags,
            dns_cache: Arc::clone(&self.dns_cache),
            trait_: self.trait_.clone(),
        })
    }

    fn reset(&self) {
        self.dns_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();

        self.client.reset();
    }
}
