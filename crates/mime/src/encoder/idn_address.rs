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
use crate::exception::{Class, Error, Result};

/// `IdnAddressEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IdnAddressEncoder;

/// `idn_to_ascii($domain, IDNA_DEFAULT | IDNA_USE_STD3_RULES |
/// IDNA_CHECK_BIDI | IDNA_CHECK_CONTEXTJ |
/// IDNA_NONTRANSITIONAL_TO_ASCII, INTL_IDNA_VARIANT_UTS46)`.
pub(crate) fn idn_to_ascii(domain: &[u8]) -> Option<String> {
    use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
    Uts46::new()
        .to_ascii(
            domain,
            AsciiDenyList::STD3,
            Hyphens::Check,
            DnsLength::VerifyAllowRootDot,
        )
        .ok()
        .map(std::borrow::Cow::into_owned)
}

impl AddressEncoderInterface for IdnAddressEncoder {
    fn encode_string(&self, address: &[u8]) -> Result<Vec<u8>> {
        if let Some(i) = address.iter().rposition(|&b| b == b'@') {
            let (local, domain) = (&address[..i], &address[i + 1..]);
            if !domain.is_ascii() {
                let mut encoded = local.to_vec();
                encoded.push(b'@');
                let domain_ascii = idn_to_ascii(domain).ok_or_else(|| {
                    Error::new(
                        Class::AddressEncoder,
                        format!(
                            "The domain \"{}\" contains invalid characters and cannot be converted to an ASCII representation.",
                            String::from_utf8_lossy(domain)
                        ),
                    )
                })?;
                encoded.extend_from_slice(domain_ascii.as_bytes());
                return Ok(encoded);
            }
        }
        Ok(address.to_vec())
    }
}
