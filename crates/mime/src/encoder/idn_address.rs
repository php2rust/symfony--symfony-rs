//! Port of Symfony\Component\Mime\Encoder\IdnAddressEncoder.
//!
//! `idn_to_ascii()` (UTS #46, nontransitional, STD3 rules, bidi and
//! joiner checks) is the `idna` crate's; a domain it refuses gives PHP's
//! `false`, which `sprintf('%s')` writes as an empty string.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/IdnAddressEncoder.php

use super::AddressEncoderInterface;
use crate::exception::Result;

/// `IdnAddressEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IdnAddressEncoder;

/// `idn_to_ascii($domain, IDNA_DEFAULT | IDNA_USE_STD3_RULES |
/// IDNA_CHECK_BIDI | IDNA_CHECK_CONTEXTJ |
/// IDNA_NONTRANSITIONAL_TO_ASCII, INTL_IDNA_VARIANT_UTS46)`.
pub(crate) fn idn_to_ascii(domain: &str) -> Option<String> {
    use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
    Uts46::new()
        .to_ascii(
            domain.as_bytes(),
            AsciiDenyList::STD3,
            Hyphens::Check,
            DnsLength::VerifyAllowRootDot,
        )
        .ok()
        .map(std::borrow::Cow::into_owned)
}

impl AddressEncoderInterface for IdnAddressEncoder {
    fn encode_string(&self, address: &str) -> Result<String> {
        if let Some(i) = address.rfind('@') {
            let (local, domain) = (&address[..i], &address[i + 1..]);
            if !domain.is_ascii() {
                return Ok(format!(
                    "{local}@{}",
                    idn_to_ascii(domain).unwrap_or_default()
                ));
            }
        }
        Ok(address.to_owned())
    }
}
