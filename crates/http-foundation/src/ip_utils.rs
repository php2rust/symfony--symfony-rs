//! Port of Symfony\Component\HttpFoundation\IpUtils.php (v8.2.3):
//! `checkIp()`, `checkIp4()`, `checkIp6()`, `anonymize()`,
//! `isPrivateIp()`, `PRIVATE_SUBNETS` and `PRIVATE_RANGES`.
//!
//! v8.1.15's hardening is ported: `PRIVATE_RANGES` (no prefix a remote
//! client can present as its own) and the IPv4-mapped check, where
//! `::ffff:a.b.c.d` is also matched against IPv4 subnets as that host.
//! The PHP built-ins it calls are `php2rs_compatibility_tools::value::net`. A netmask is a string
//! compared with ints and used as a number under PHP 8's rules
//! (`php2rs_compatibility_tools::value::numeric`): `"8.5"` acts as 8, and a leading-numeric `"1x"`
//! passed to `substr_compare()` is a `TypeError`, as in PHP.
//!
//! The results cache (`$checkedIps`, at most about 1,000 entries, least
//! recently used dropped 500 at a time) is per thread; PHP's lives for
//! one request. Since its key joins the two strings with `-`, two calls
//! can share an entry, as in PHP.
//!
//! IPv6 support is always present, so `checkIp6()` never throws PHP's
//! "Unable to check Ipv6" `RuntimeException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation IpUtils.php

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use php2rs_compatibility_tools::value::net;

use crate::exception::{Class, Error, Result};

/// `IpUtils::PRIVATE_SUBNETS`: ranges a server must not connect to. A deny
/// list for outgoing requests; not an allow list of trusted proxies.
pub const PRIVATE_SUBNETS: [&str; 30] = [
    "127.0.0.0/8",     // RFC1700 (Loopback)
    "10.0.0.0/8",      // RFC1918
    "192.168.0.0/16",  // RFC1918
    "192.0.0.0/24",    // IETF Protocol Assignments (RFC 6890)
    "192.0.2.0/24",    // Documentation Ranges TEST-NET-1 (RFC 5737)
    "198.51.100.0/24", // Documentation Ranges TEST-NET-2 (RFC 5737)
    "203.0.113.0/24",  // Documentation Ranges TEST-NET-3 (RFC 5737)
    "172.16.0.0/12",   // RFC1918
    "169.254.0.0/16",  // RFC3927
    "192.88.99.0/24",  // 6to4 Relay Anycast (RFC 7526, deprecated)
    "198.18.0.0/15",   // IPv4 Benchmarking (RFC 2544)
    "0.0.0.0/8",       // RFC5735
    "240.0.0.0/4",     // RFC1112
    "100.64.0.0/10",   // RFC6598
    "224.0.0.0/4",     // RFC5771 (IPv4 multicast)
    "::1/128",         // Loopback
    "fc00::/7",        // Unique Local Address
    "fe80::/10",       // Link Local Address
    "fec0::/10",       // Site-Local Addresses, deprecated by RFC 3879
    "::ffff:0:0/96",   // IPv4-mapped IPv6 addresses (RFC 4291 section 2.5.5.2)
    "::/128",          // Unspecified address
    "::/96",           // IPv4-compatible IPv6 addresses (RFC 4291 section 2.5.5.1)
    "100::/64",        // Discard prefix (RFC 6666)
    "2002::/16",       // 6to4 (RFC 3056)
    "2001::/32",       // Teredo tunneling (RFC 4380)
    "2001:db8::/32",   // Documentation Ranges (RFC 3849)
    "2001:0002::/48",  // IPv6 Benchmarking (RFC 5180 and corrections)
    "64:ff9b::/96",    // NAT64 well-known prefix (RFC 6052)
    "64:ff9b:1::/48",  // NAT64 local-use prefix (RFC 8215)
    "ff00::/8",        // RFC4291 (IPv6 multicast)
];

/// `IpUtils::PRIVATE_RANGES`: private networks a reverse proxy can live
/// in, usable as an allow list (`Request::setTrustedProxies()`'s
/// `private_ranges`).
pub const PRIVATE_RANGES: [&str; 9] = [
    "127.0.0.0/8",    // RFC1700 (Loopback)
    "10.0.0.0/8",     // RFC1918
    "172.16.0.0/12",  // RFC1918
    "192.168.0.0/16", // RFC1918
    "169.254.0.0/16", // RFC3927
    "100.64.0.0/10",  // RFC6598
    "::1/128",        // Loopback
    "fc00::/7",       // Unique Local Address
    "fe80::/10",      // Link Local Address
];

/// `self::$checkedIps`: insertion order kept by a sequence number, so an
/// entry can move last (LRU) and the oldest 500 can be dropped.
#[derive(Default)]
struct Cache {
    entries: HashMap<String, (u64, bool)>,
    order: BTreeMap<u64, String>,
    next: u64,
}

impl Cache {
    fn get(&mut self, key: &str) -> Option<bool> {
        let (seq, value) = *self.entries.get(key)?;
        self.order.remove(&seq);
        self.push(key.to_owned(), value);
        Some(value)
    }

    fn set(&mut self, key: String, value: bool) -> bool {
        if self.entries.len() > 1000 {
            // array_slice($checkedIps, 500, null, true)
            let dropped: Vec<u64> = self.order.keys().take(500).copied().collect();
            for seq in dropped {
                if let Some(old) = self.order.remove(&seq) {
                    self.entries.remove(&old);
                }
            }
        }
        // Assigning to a key already present keeps its place, as a PHP
        // array does.
        match self.entries.get_mut(&key) {
            Some(entry) => entry.1 = value,
            None => self.push(key, value),
        }
        value
    }

    fn push(&mut self, key: String, value: bool) {
        let seq = self.next;
        self.next += 1;
        self.order.insert(seq, key.clone());
        self.entries.insert(key, (seq, value));
    }
}

thread_local! {
    static CHECKED_IPS: RefCell<Cache> = RefCell::new(Cache::default());
}

fn cached(key: &str) -> Option<bool> {
    CHECKED_IPS.with(|cache| cache.borrow_mut().get(key))
}

fn cache(key: String, value: bool) -> bool {
    CHECKED_IPS.with(|cache| cache.borrow_mut().set(key, value))
}

/// The number of entries in this thread's results cache
/// (`IpUtils::$checkedIps`), for IpUtilsTest's `testCacheSizeLimit`.
#[doc(hidden)]
pub fn checked_ips_count() -> usize {
    CHECKED_IPS.with(|cache| cache.borrow().entries.len())
}

fn value_error(message: impl std::fmt::Display) -> Error {
    Error::new(Class::PhpValueError, message.to_string())
}

/// `IpUtils::checkIp($requestIp, $ips)`; a single subnet is a one-element
/// slice.
pub fn check_ip(request_ip: &str, ips: &[&str]) -> Result<bool> {
    let v6 = request_ip.matches(':').count() > 1;
    let mut embedded_ip4 = None;
    if v6 && net::validate_ip(request_ip.as_bytes(), false, true) {
        let packed = net::inet_pton(request_ip.as_bytes()).map_err(value_error)?;
        if let Some(packed) = packed
            && packed.len() == 16
            && packed[..12] == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]
        {
            embedded_ip4 = net::inet_ntop(&packed[12..]);
        }
    }
    for ip in ips {
        let matched = if v6 {
            check_ip6(request_ip, ip)
        } else {
            check_ip4(request_ip, ip)?
        };
        if matched {
            return Ok(true);
        }
        if let Some(embedded) = &embedded_ip4
            && !ip.contains(':')
            && check_ip4(embedded, ip)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `IpUtils::checkIp4($requestIp, $ip)`.
pub fn check_ip4(request_ip: &str, ip: &str) -> Result<bool> {
    let key = format!("{request_ip}-{ip}-v4");
    if let Some(value) = cached(&key) {
        return Ok(value);
    }
    if !net::validate_ip(request_ip.as_bytes(), true, false) {
        return Ok(cache(key, false));
    }
    let (address, netmask) = match ip.split_once('/') {
        Some((address, netmask)) => {
            if netmask == "0" {
                let valid = net::validate_ip(address.as_bytes(), true, false);
                return Ok(cache(key, valid));
            }
            match netmask_bits(netmask) {
                Some(bits @ 0..=32) => (address, bits),
                _ => return Ok(cache(key, false)),
            }
        }
        None => (ip, 32),
    };
    let Some(long) = net::ip2long(address.as_bytes()).map_err(value_error)? else {
        return Ok(cache(key, false));
    };
    let request_long = net::ip2long(request_ip.as_bytes())
        .map_err(value_error)?
        .unwrap_or(0);
    // substr_compare(sprintf('%032b', ...), sprintf('%032b', ...), 0, $netmask)
    let shift = 32 - netmask;
    let same = netmask == 0 || (request_long >> shift) == (long >> shift);
    Ok(cache(key, same))
}

/// `IpUtils::checkIp6($requestIp, $ip)`.
pub fn check_ip6(request_ip: &str, ip: &str) -> bool {
    let key = format!("{request_ip}-{ip}-v6");
    if let Some(value) = cached(&key) {
        return value;
    }
    if !net::validate_ip(request_ip.as_bytes(), false, true) {
        return cache(key, false);
    }
    let (address, netmask) = if let Some((address, netmask)) = ip.split_once('/') {
        if !net::validate_ip(address.as_bytes(), false, true) {
            return cache(key, false);
        }
        if !netmask.is_empty() && netmask.bytes().all(|b| b == b'0') {
            // (bool) unpack('n*', @inet_pton($address))
            return cache(key, true);
        }
        match netmask_bits(netmask) {
            Some(bits @ 1..=128) => (address, bits),
            _ => return cache(key, false),
        }
    } else {
        if !net::validate_ip(ip.as_bytes(), false, true) {
            return cache(key, false);
        }
        (ip, 128)
    };
    let (Some(bytes_addr), Some(bytes_test)) = (
        net::parse_ipv6(address.as_bytes()),
        net::parse_ipv6(request_ip.as_bytes()),
    ) else {
        return cache(key, false);
    };
    let shift = 128 - netmask;
    let same = u128::from_be_bytes(bytes_addr) >> shift == u128::from_be_bytes(bytes_test) >> shift;
    cache(key, same)
}

/// `ctype_digit($netmask) ? (int) $netmask : null`.
fn netmask_bits(netmask: &str) -> Option<u32> {
    (!netmask.is_empty() && netmask.bytes().all(|b| b.is_ascii_digit()))
        .then(|| netmask.parse().unwrap_or(u32::MAX))
}

/// `IpUtils::anonymize($ip, $v4Bytes, $v6Bytes)`.
pub fn anonymize(ip: &str, v4_bytes: i64, v6_bytes: i64) -> Result<String> {
    let (Ok(v4), Ok(v6)) = (usize::try_from(v4_bytes), usize::try_from(v6_bytes)) else {
        return Err(Error::new(
            Class::PhpInvalidArgument,
            "Cannot anonymize less than 0 bytes.",
        ));
    };
    if v4 > 4 || v6 > 16 {
        return Err(Error::new(
            Class::PhpInvalidArgument,
            "Cannot anonymize more than 4 bytes for IPv4 and 16 bytes for IPv6.",
        ));
    }
    let unwrapped = ip.strip_prefix('[').and_then(|ip| ip.strip_suffix(']'));
    let wrapped = unwrapped.is_some();
    let ip = unwrapped.unwrap_or(ip);
    // RFC 4007 scope: only the address before `%` is kept.
    let ip = ip.split_once('%').map_or(ip, |(address, _)| address);
    // `@` silences inet_pton()'s warning but not its ValueError; `false`
    // then reaches `$packedAddress & inet_pton($mask)`, a TypeError.
    let Some(packed) = net::inet_pton(ip.as_bytes()).map_err(value_error)? else {
        return Err(Error::new(
            Class::PhpTypeError,
            "Unsupported operand types: bool & string",
        ));
    };
    // v4Bytes <= 4 and v6Bytes <= 16 here.
    let mapped_mask = |prefix: &str| {
        let hex = format!("{prefix}{}{}", "ff".repeat(4 - v4), "00".repeat(v4));
        let groups: Vec<&str> = (0..hex.len())
            .step_by(4)
            .map(|i| &hex[i..(i + 4).min(hex.len())])
            .collect();
        format!("::{}", groups.join(":"))
    };
    let mask = if packed.len() == 4 {
        let mut parts = vec!["255"; 4 - v4];
        parts.extend(std::iter::repeat_n("0", v4));
        parts.join(".")
    } else if packed.starts_with(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]) {
        mapped_mask("ffff")
    } else if packed.starts_with(&[0; 12]) {
        mapped_mask("")
    } else {
        let hex = format!("{}{}", "ff".repeat(16 - v6), "00".repeat(v6));
        let groups: Vec<&str> = (0..32).step_by(4).map(|i| &hex[i..i + 4]).collect();
        groups.join(":")
    };
    let mask = net::inet_pton(mask.as_bytes())
        .map_err(value_error)?
        .unwrap_or_default();
    let anded: Vec<u8> = packed.iter().zip(&mask).map(|(a, b)| a & b).collect();
    let text = net::inet_ntop(&anded).unwrap_or_default();
    Ok(if wrapped { format!("[{text}]") } else { text })
}

/// `IpUtils::isPrivateIp($requestIp)`: whether it lies in
/// `PRIVATE_SUBNETS`; a `ValueError` for a string that is not an IP.
///
/// An IPv4-mapped, 6to4, Teredo or NAT64 address is checked as the IPv4
/// address it embeds: connecting to it reaches that IPv4 address, and a
/// client can present it only when that IPv4 address is its own.
pub fn is_private_ip(request_ip: &str) -> Result<bool> {
    if !net::validate_ip(request_ip.as_bytes(), false, false) {
        return Err(value_error(format!(
            "\"{request_ip}\" is not a valid IP address."
        )));
    }
    let embedded = embedded_ip4(request_ip);
    check_ip(embedded.as_deref().unwrap_or(request_ip), &PRIVATE_SUBNETS)
}

/// `getEmbeddedIp4($ip)`.
fn embedded_ip4(ip: &str) -> Option<String> {
    let packed = net::parse_ipv6(ip.as_bytes())?;
    let octets = match packed {
        // IPv4-mapped (::ffff:0:0/96): the last 32 bits
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, ip4 @ ..]
        // NAT64 with the well-known prefix (64:ff9b::/96): the last 32 bits
        | [0, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0, ip4 @ ..]
        // 6to4 (2002::/16): the 32 bits after the prefix
        | [0x20, 0x02, ip4 @ .., _, _, _, _, _, _, _, _, _, _] => ip4,
        // Teredo (2001::/32): the public address of the client, inverted in the last 32 bits
        [0x20, 0x01, 0, 0, _, _, _, _, _, _, _, _, inverted @ ..] => {
            inverted.map(|octet: u8| !octet)
        }
        _ => return None,
    };
    net::inet_ntop(&octets)
}
