//! Port of Symfony\Component\KeyManagement\BlindIndex\Projection\*.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use php2rs_compatibility_tools::intl::idn;
use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::string::trim;

use super::ProjectionInterface;

/// `final class Verbatim`: the value byte for byte.
#[derive(Debug, Clone, Copy, Default)]
pub struct Verbatim;

impl ProjectionInterface for Verbatim {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\BlindIndex\\Projection\\Verbatim"
    }

    fn project(&self, value: &[u8]) -> PhpString {
        PhpString::from(value)
    }
}

/// `final class Email`: an address with its domain folded. The local part
/// is case-sensitive, as RFC 5321 says: an application that wants another
/// rule folds the address before it stores it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Email;

impl ProjectionInterface for Email {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\BlindIndex\\Projection\\Email"
    }

    fn project(&self, value: &[u8]) -> PhpString {
        let value = trim(value);
        let (local, domain) = value.split_at(domain_offset(value));
        if local.is_empty() {
            return PhpString::from(value);
        }
        PhpString::from([local, &fold(domain)].concat())
    }
}

/// `final class EmailDomain`: the domain of an address, or a bare domain,
/// in its ASCII form of UTS #46.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmailDomain;

impl ProjectionInterface for EmailDomain {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\BlindIndex\\Projection\\EmailDomain"
    }

    fn project(&self, value: &[u8]) -> PhpString {
        let value = trim(value);
        PhpString::from(fold(&value[domain_offset(value)..]))
    }
}

/// What follows the last `@`; 0 without one.
fn domain_offset(value: &[u8]) -> usize {
    value
        .iter()
        .rposition(|byte| *byte == b'@')
        .map_or(0, |at| at + 1)
}

/// `EmailDomain::fold($domain)`: a domain that is not a valid
/// internationalized one is put in lowercase.
fn fold(domain: &[u8]) -> Vec<u8> {
    if domain.is_empty() {
        return Vec::new();
    }
    let flags = idn::IDNA_DEFAULT
        | idn::IDNA_USE_STD3_RULES
        | idn::IDNA_CHECK_BIDI
        | idn::IDNA_CHECK_CONTEXTJ
        | idn::IDNA_NONTRANSITIONAL_TO_ASCII;
    idn::idn_to_ascii(domain, flags, idn::INTL_IDNA_VARIANT_UTS46)
        .ok()
        .and_then(idn::IdnConversion::into_domain)
        // `?:`: the string "0" is false too.
        .filter(|ascii| !ascii.is_empty() && ascii != "0")
        .map_or_else(|| mb_strtolower(domain), String::into_bytes)
}

/// `mb_strtolower($string)`: bytes that are not UTF-8 become `?`.
fn mb_strtolower(string: &[u8]) -> Vec<u8> {
    let mut text = String::with_capacity(string.len());
    for chunk in string.utf8_chunks() {
        text.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            text.push('?');
        }
    }
    symfony_string::mb::strtolower(&text).into_bytes()
}
