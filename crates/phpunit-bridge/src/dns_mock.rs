//! `DnsMock`: PHP's DNS functions on mocked hosts.
//!
//! [`with_mocked_hosts`] sets, for the current thread, the records each
//! host has; while any host is mocked, the functions answer from them
//! alone. Without mocked hosts they ask the system: `gethostbyname()` and
//! `gethostbynamel()` go through the system resolver (`getaddrinfo`, as
//! the standard library reaches it). The standard library has no reverse
//! lookup and no record queries, so there `gethostbyaddr()` gives the
//! address back (PHP's answer for an address without a PTR record) and
//! `checkdnsrr()`, `getmxrr()` and `dns_get_record()` give PHP's answers
//! for a host without records (`false`, `false` with empty lists, an empty
//! list).
//!
//! PHP's `DnsMock::register($class)` declares the functions in the test
//! class's namespace; Rust has no namespaced function fallback, so callers
//! call this module's functions and `register()` is not ported.
//!
//! Upstream: symfony/phpunit-bridge DnsMock.php

use std::cell::RefCell;
use std::net::{IpAddr, ToSocketAddrs};

/// `DNS_A`.
pub const DNS_A: i64 = 1;
/// `DNS_NS`.
pub const DNS_NS: i64 = 2;
/// `DNS_CNAME`.
pub const DNS_CNAME: i64 = 16;
/// `DNS_SOA`.
pub const DNS_SOA: i64 = 32;
/// `DNS_PTR`.
pub const DNS_PTR: i64 = 2048;
/// `DNS_HINFO`.
pub const DNS_HINFO: i64 = 4096;
/// `DNS_CAA`.
pub const DNS_CAA: i64 = 8192;
/// `DNS_MX`.
pub const DNS_MX: i64 = 16384;
/// `DNS_TXT`.
pub const DNS_TXT: i64 = 32768;
/// `DNS_A6`.
pub const DNS_A6: i64 = 16_777_216;
/// `DNS_SRV`.
pub const DNS_SRV: i64 = 33_554_432;
/// `DNS_NAPTR`.
pub const DNS_NAPTR: i64 = 67_108_864;
/// `DNS_AAAA`.
pub const DNS_AAAA: i64 = 134_217_728;
/// `DNS_ALL`.
pub const DNS_ALL: i64 = 251_721_779;
/// `DNS_ANY`.
pub const DNS_ANY: i64 = 268_435_456;

/// `DnsMock::$dnsTypes`: the record types and their `DNS_*` flag. `CAA`
/// is 0 on Windows, as upstream has it.
const DNS_TYPES: &[(&str, i64)] = &[
    ("A", DNS_A),
    ("MX", DNS_MX),
    ("NS", DNS_NS),
    ("SOA", DNS_SOA),
    ("PTR", DNS_PTR),
    ("CNAME", DNS_CNAME),
    ("AAAA", DNS_AAAA),
    ("A6", DNS_A6),
    ("SRV", DNS_SRV),
    ("NAPTR", DNS_NAPTR),
    ("TXT", DNS_TXT),
    ("HINFO", DNS_HINFO),
    ("CAA", if cfg!(windows) { 0 } else { DNS_CAA }),
];

fn dns_type(name: &str) -> Option<i64> {
    DNS_TYPES
        .iter()
        .find(|(type_, _)| *type_ == name)
        .map(|(_, flag)| *flag)
}

/// A value of a DNS record array: a string (`'type'`, `'ip'`, `'host'`,
/// ...) or an integer (`'ttl'`, `'pri'`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsValue {
    Int(i64),
    String(String),
}

impl DnsValue {
    /// The string, `None` for an integer.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            Self::Int(_) => None,
        }
    }

    /// `(string) $value`.
    pub fn to_php_string(&self) -> String {
        match self {
            Self::String(text) => text.clone(),
            Self::Int(number) => number.to_string(),
        }
    }

    /// `(int) $value` (a string's leading integer, 0 for none).
    pub fn to_php_int(&self) -> i64 {
        match self {
            Self::Int(number) => *number,
            Self::String(text) => {
                let text = text.trim_start();
                let sign = usize::from(text.starts_with(['-', '+']));
                let end = text
                    .get(sign..)
                    .and_then(|rest| rest.find(|c: char| !c.is_ascii_digit()))
                    .map_or(text.len(), |at| at + sign);
                text.get(..end)
                    .and_then(|number| number.parse().ok())
                    .unwrap_or(0)
            }
        }
    }
}

impl From<&str> for DnsValue {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

impl From<String> for DnsValue {
    fn from(text: String) -> Self {
        Self::String(text)
    }
}

impl From<i64> for DnsValue {
    fn from(number: i64) -> Self {
        Self::Int(number)
    }
}

/// A DNS record as `dns_get_record()` returns it: an array of string keys
/// (`'host'`, `'class'`, `'ttl'`, `'type'`, `'ip'`, ...), in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DnsRecord {
    fields: Vec<(String, DnsValue)>,
}

impl DnsRecord {
    /// An empty record.
    pub const fn new() -> Self {
        Self { fields: Vec::new() }
    }

    /// `$record[$key] = $value`: replaces the value in place, or appends
    /// the key.
    pub fn set(&mut self, key: &str, value: impl Into<DnsValue>) {
        let value = value.into();
        match self.fields.iter_mut().find(|(k, _)| k == key) {
            Some((_, existing)) => *existing = value,
            None => self.fields.push((key.to_owned(), value)),
        }
    }

    /// The record with `$record[$key] = $value`.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl Into<DnsValue>) -> Self {
        self.set(key, value);
        self
    }

    /// `$record[$key] ?? null`.
    pub fn get(&self, key: &str) -> Option<&DnsValue> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `$record['type']` when it is a string.
    pub fn record_type(&self) -> Option<&str> {
        self.get("type").and_then(DnsValue::as_str)
    }

    /// The keys and values, in order.
    pub fn fields(&self) -> &[(String, DnsValue)] {
        &self.fields
    }

    /// `$record[$key] === $value` for a string.
    fn is(&self, key: &str, value: &str) -> bool {
        self.get(key).and_then(DnsValue::as_str) == Some(value)
    }

    /// `(string) $record[$key]`, PHP's `null` (a missing key) being "".
    fn string(&self, key: &str) -> String {
        self.get(key)
            .map_or_else(String::new, DnsValue::to_php_string)
    }
}

impl<K: AsRef<str>, const N: usize> From<[(K, DnsValue); N]> for DnsRecord {
    fn from(fields: [(K, DnsValue); N]) -> Self {
        fields
            .into_iter()
            .fold(Self::new(), |record, (key, value)| {
                record.with(key.as_ref(), value)
            })
    }
}

thread_local! {
    /// The mocked hosts and their records, in order.
    static HOSTS: RefCell<Vec<(String, Vec<DnsRecord>)>> = const { RefCell::new(Vec::new()) };
}

/// `DnsMock::withMockedHosts($hosts)`: the mocked hosts of this thread
/// and their records as `dns_get_record()` returns them; none gives the
/// system's answers back.
pub fn with_mocked_hosts<H: Into<String>>(hosts: impl IntoIterator<Item = (H, Vec<DnsRecord>)>) {
    let mut mocked: Vec<(String, Vec<DnsRecord>)> = Vec::new();
    for (host, records) in hosts {
        let host = host.into();
        match mocked.iter_mut().find(|(h, _)| *h == host) {
            Some((_, existing)) => *existing = records,
            None => mocked.push((host, records)),
        }
    }
    HOSTS.with(|hosts| *hosts.borrow_mut() = mocked);
}

/// `None` without mocked hosts, else what `answer` gives for them.
fn mocked<T>(answer: impl FnOnce(&[(String, Vec<DnsRecord>)]) -> T) -> Option<T> {
    HOSTS.with(|hosts| {
        let hosts = hosts.borrow();
        (!hosts.is_empty()).then(|| answer(&hosts))
    })
}

fn records_of<'a>(
    hosts: &'a [(String, Vec<DnsRecord>)],
    hostname: &str,
) -> Option<&'a [DnsRecord]> {
    hosts
        .iter()
        .find(|(host, _)| host == hostname)
        .map(|(_, records)| records.as_slice())
}

/// `checkdnsrr($hostname, $type)` (PHP's default type is `"MX"`).
pub fn checkdnsrr(hostname: &str, type_: &str) -> bool {
    mocked(|hosts| {
        let Some(records) = records_of(hosts, hostname) else {
            return false;
        };
        let type_ = type_.to_ascii_uppercase();
        records.iter().any(|record| {
            record.is("type", &type_)
                || ("ANY" == type_
                    && record
                        .record_type()
                        .is_some_and(|t| dns_type(t).is_some() && "HINFO" != t))
        })
    })
    // The standard library makes no record queries: no record.
    .unwrap_or(false)
}

/// `dns_check_record()`, an alias of [`checkdnsrr`].
pub fn dns_check_record(hostname: &str, type_: &str) -> bool {
    checkdnsrr(hostname, type_)
}

/// `getmxrr($hostname, &$mxhosts, &$weight)`: fills `mxhosts` (and
/// `weight`) with the MX records' hosts (and priorities).
pub fn getmxrr(hostname: &str, mxhosts: &mut Vec<String>, weight: Option<&mut Vec<i64>>) -> bool {
    mxhosts.clear();
    let mut weights = Vec::new();
    mocked(|hosts| {
        for record in records_of(hosts, hostname).unwrap_or_default() {
            if record.is("type", "MX") {
                mxhosts.push(record.string("host"));
                weights.push(record.get("pri").map_or(0, DnsValue::to_php_int));
            }
        }
    });
    // Without mocked hosts: the standard library makes no MX queries, so
    // both lists stay empty, as for a host without MX records.
    if let Some(weight) = weight {
        *weight = weights;
    }
    !mxhosts.is_empty()
}

/// `dns_get_mx()`, an alias of [`getmxrr`].
pub fn dns_get_mx(
    hostname: &str,
    mxhosts: &mut Vec<String>,
    weight: Option<&mut Vec<i64>>,
) -> bool {
    getmxrr(hostname, mxhosts, weight)
}

/// `gethostbyaddr($ipAddress)`: the host whose `A` or `AAAA` record has
/// the address, else the address. `None` is PHP's `false`, for a text
/// that is not an address (without mocked hosts).
pub fn gethostbyaddr(ip_address: &str) -> Option<String> {
    mocked(|hosts| {
        hosts
            .iter()
            .find(|(_, records)| {
                records.iter().any(|record| {
                    (record.is("type", "A") && record.is("ip", ip_address))
                        || (record.is("type", "AAAA") && record.is("ipv6", ip_address))
                })
            })
            .map_or_else(|| ip_address.to_owned(), |(host, _)| host.clone())
    })
    .or_else(|| {
        // The standard library has no reverse lookup: PHP's answer for an
        // address without a PTR record.
        ip_address
            .parse::<IpAddr>()
            .ok()
            .map(|_| ip_address.to_owned())
    })
}

/// The system's IPv4 addresses of `hostname`, in order, without repeats.
fn resolve_ipv4(hostname: &str) -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();
    if let Ok(addresses) = (hostname, 0).to_socket_addrs() {
        for address in addresses {
            if let IpAddr::V4(ip) = address.ip() {
                let ip = ip.to_string();
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
    }
    ips
}

/// `gethostbyname($hostname)`: the first `A` record's address, else the
/// host name.
pub fn gethostbyname(hostname: &str) -> String {
    mocked(|hosts| {
        records_of(hosts, hostname)
            .unwrap_or_default()
            .iter()
            .find(|record| record.is("type", "A"))
            .map_or_else(|| hostname.to_owned(), |record| record.string("ip"))
    })
    .unwrap_or_else(|| {
        resolve_ipv4(hostname)
            .into_iter()
            .next()
            .unwrap_or_else(|| hostname.to_owned())
    })
}

/// `gethostbynamel($hostname)`: the `A` records' addresses; `None` is
/// PHP's `false`, for an unknown host.
pub fn gethostbynamel(hostname: &str) -> Option<Vec<String>> {
    mocked(|hosts| {
        records_of(hosts, hostname).map(|records| {
            records
                .iter()
                .filter(|record| record.is("type", "A"))
                .map(|record| record.string("ip"))
                .collect()
        })
    })
    .unwrap_or_else(|| {
        let ips = resolve_ipv4(hostname);
        (!ips.is_empty()).then_some(ips)
    })
}

/// `dns_get_record($hostname, $type, &$authns, &$addtl, $raw)` (PHP's
/// default type is [`DNS_ANY`]): the host's records of the types in
/// `type_`, each with `host`, `class` (`IN`), `ttl` (1) and `type` first.
/// `None` is PHP's `false`, for a host that is not mocked. The mock leaves
/// `authns` and `addtl` alone and ignores `raw`, as upstream does.
pub fn dns_get_record(
    hostname: &str,
    type_: i64,
    authns: Option<&mut Vec<DnsRecord>>,
    addtl: Option<&mut Vec<DnsRecord>>,
    raw: bool,
) -> Option<Vec<DnsRecord>> {
    let _ = (raw, authns, addtl);
    mocked(|hosts| {
        let records = records_of(hosts, hostname)?;
        let type_ = if DNS_ANY == type_ { DNS_ALL } else { type_ };
        Some(
            records
                .iter()
                .filter(|record| record.record_type().and_then(dns_type).unwrap_or(0) & type_ != 0)
                .map(|record| {
                    let mut merged = DnsRecord::new()
                        .with("host", hostname)
                        .with("class", "IN")
                        .with("ttl", 1_i64)
                        .with(
                            "type",
                            record
                                .get("type")
                                .cloned()
                                .unwrap_or(DnsValue::String(String::new())),
                        );
                    for (key, value) in record.fields() {
                        merged.set(key, value.clone());
                    }
                    merged
                })
                .collect(),
        )
    })
    // The standard library makes no record queries: PHP's answer for a
    // host without records.
    .unwrap_or_else(|| Some(Vec::new()))
}
