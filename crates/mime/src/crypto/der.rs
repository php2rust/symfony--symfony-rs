//! The DER encoding of the PKCS #7 structures OpenSSL writes for
//! `openssl_pkcs7_sign()` and `openssl_pkcs7_encrypt()`, and the reading
//! of PEM files and X.509 certificates the S/MIME classes need (the
//! issuer, the serial number and the public key of a certificate).
//!
//! This is the part of OpenSSL's ASN.1 code the port needs, written in
//! Rust so that the crate links no C library.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;

/// The tags of the universal types this code writes.
pub mod tag {
    pub const INTEGER: u8 = 0x02;
    pub const OCTET_STRING: u8 = 0x04;
    pub const NULL: u8 = 0x05;
    pub const OID: u8 = 0x06;
    pub const UTC_TIME: u8 = 0x17;
    pub const SEQUENCE: u8 = 0x30;
    pub const SET: u8 = 0x31;
    /// `[0]` constructed (`EXPLICIT`, or `IMPLICIT` of a constructed type).
    pub const CONTEXT_0: u8 = 0xa0;
    /// `[0] IMPLICIT` of a primitive type.
    pub const CONTEXT_0_PRIMITIVE: u8 = 0x80;
}

/// A tag, its length and `content`.
#[must_use]
pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 0x80 {
        out.push(u8::try_from(len).unwrap_or(0));
    } else {
        let bytes = len.to_be_bytes();
        let skip = bytes.iter().take_while(|&&b| b == 0).count();
        out.push(0x80 | u8::try_from(bytes.len() - skip).unwrap_or(0));
        out.extend_from_slice(&bytes[skip..]);
    }
    out.extend_from_slice(content);
    out
}

/// A `SEQUENCE` of the encoded `items`.
#[must_use]
pub fn sequence(items: &[&[u8]]) -> Vec<u8> {
    tlv(tag::SEQUENCE, &items.concat())
}

/// A `SET OF` the encoded `items`, sorted as DER sorts them.
#[must_use]
pub fn set_of(items: &[Vec<u8>]) -> Vec<u8> {
    let mut items = items.to_vec();
    items.sort();
    tlv(tag::SET, &items.concat())
}

/// An `INTEGER` of a non-negative value.
#[must_use]
pub fn integer(value: u64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let skip = bytes
        .iter()
        .take(bytes.len() - 1)
        .take_while(|&&b| b == 0)
        .count();
    let mut content = Vec::new();
    if bytes[skip] & 0x80 != 0 {
        content.push(0);
    }
    content.extend_from_slice(&bytes[skip..]);
    tlv(tag::INTEGER, &content)
}

/// An `OCTET STRING`.
#[must_use]
pub fn octet_string(bytes: &[u8]) -> Vec<u8> {
    tlv(tag::OCTET_STRING, bytes)
}

/// `NULL`.
#[must_use]
pub fn null() -> Vec<u8> {
    tlv(tag::NULL, &[])
}

/// An `OBJECT IDENTIFIER` in dotted form (`"1.2.840.113549.1.7.1"`).
#[must_use]
pub fn oid(dotted: &str) -> Vec<u8> {
    let arcs: Vec<u64> = dotted.split('.').filter_map(|a| a.parse().ok()).collect();
    let mut content = Vec::new();
    if let [first, second, rest @ ..] = arcs.as_slice() {
        base128(first * 40 + second, &mut content);
        for &arc in rest {
            base128(arc, &mut content);
        }
    }
    tlv(tag::OID, &content)
}

fn base128(mut value: u64, out: &mut Vec<u8>) {
    let mut digits = vec![u8::try_from(value & 0x7f).unwrap_or(0)];
    value >>= 7;
    while value > 0 {
        digits.push(0x80 | u8::try_from(value & 0x7f).unwrap_or(0));
        value >>= 7;
    }
    digits.reverse();
    out.extend(digits);
}

/// An `AlgorithmIdentifier` with `NULL` parameters.
#[must_use]
pub fn algorithm_null(dotted: &str) -> Vec<u8> {
    sequence(&[&oid(dotted), &null()])
}

/// A `UTCTime` of a Unix time (`YYMMDDHHMMSSZ`).
#[must_use]
pub fn utc_time(unix: i64) -> Vec<u8> {
    let days = unix.div_euclid(86_400);
    let seconds = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let text = format!(
        "{:02}{month:02}{day:02}{:02}{:02}{:02}Z",
        year.rem_euclid(100),
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    );
    tlv(tag::UTC_TIME, text.as_bytes())
}

/// The proleptic Gregorian date of a day count from 1970-01-01.
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// An element read from DER: its tag, its content and its whole
/// encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Element<'a> {
    pub tag: u8,
    pub content: &'a [u8],
    pub encoded: &'a [u8],
}

/// The first element of `der` and what follows it.
#[must_use]
pub fn read(der: &[u8]) -> Option<(Element<'_>, &[u8])> {
    let tag = *der.first()?;
    let first = *der.get(1)?;
    let (len, header) = if first < 0x80 {
        (usize::from(first), 2)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 8 {
            return None;
        }
        let mut len = 0usize;
        for &b in der.get(2..2 + count)? {
            len = len.checked_mul(256)?.checked_add(usize::from(b))?;
        }
        (len, 2 + count)
    };
    let end = header.checked_add(len)?;
    let encoded = der.get(..end)?;
    Some((
        Element {
            tag,
            content: &encoded[header..],
            encoded,
        },
        &der[end..],
    ))
}

/// The elements of a constructed element's content.
#[must_use]
pub fn children(content: &[u8]) -> Vec<Element<'_>> {
    let mut out = Vec::new();
    let mut rest = content;
    while let Some((element, next)) = read(rest) {
        out.push(element);
        rest = next;
    }
    out
}

/// The DER of each `-----BEGIN {label}-----` block of a PEM file, with
/// its label.
#[must_use]
pub fn pem_blocks(pem: &[u8]) -> Vec<(String, Vec<u8>)> {
    let text = String::from_utf8_lossy(pem);
    let mut blocks = Vec::new();
    let mut current: Option<(String, String)> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(label) = line
            .strip_prefix("-----BEGIN ")
            .and_then(|l| l.strip_suffix("-----"))
        {
            current = Some((label.to_owned(), String::new()));
        } else if line.starts_with("-----END ") {
            if let Some((label, body)) = current.take()
                && let Some(der) = base64::decode_strict(body.as_bytes())
            {
                blocks.push((label, der));
            }
        } else if let Some((_, body)) = current.as_mut()
            && !line.contains(':')
        {
            body.push_str(line);
        }
    }
    blocks
}

/// The PEM headers of a block (`Proc-Type: 4,ENCRYPTED`): whether a
/// traditional (OpenSSL) encrypted key is in the file.
#[must_use]
pub fn has_legacy_encryption(pem: &[u8]) -> bool {
    String::from_utf8_lossy(pem)
        .lines()
        .any(|line| line.trim_start().starts_with("Proc-Type:") && line.contains("ENCRYPTED"))
}

/// An X.509 certificate: its encoding and the fields the S/MIME code
/// reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub der: Vec<u8>,
}

impl Certificate {
    /// The certificates of a PEM file (`CERTIFICATE` blocks).
    #[must_use]
    pub fn from_pem(pem: &[u8]) -> Vec<Self> {
        pem_blocks(pem)
            .into_iter()
            .filter(|(label, der)| {
                (label == "CERTIFICATE"
                    || label == "X509 CERTIFICATE"
                    || label == "TRUSTED CERTIFICATE")
                    && Self::parse(der).is_some()
            })
            .map(|(_, der)| Self { der })
            .collect()
    }

    /// `tbsCertificate`, `signatureAlgorithm` and `signatureValue`.
    fn parse(der: &[u8]) -> Option<[Element<'_>; 3]> {
        let (certificate, _) = read(der)?;
        match children(certificate.content).as_slice() {
            [tbs, algorithm, signature] if tbs.tag == tag::SEQUENCE => {
                Some([*tbs, *algorithm, *signature])
            }
            _ => None,
        }
    }

    /// The fields of `tbsCertificate`, without the optional version.
    fn tbs_fields(&self) -> Vec<Element<'_>> {
        let Some([tbs, _, _]) = Self::parse(&self.der) else {
            return Vec::new();
        };
        let mut fields = children(tbs.content);
        if fields.first().is_some_and(|f| f.tag == tag::CONTEXT_0) {
            fields.remove(0);
        }
        fields
    }

    /// The encoded `tbsCertificate` (what the issuer signed).
    #[must_use]
    pub fn tbs(&self) -> Option<&[u8]> {
        Self::parse(&self.der).map(|[tbs, _, _]| tbs.encoded)
    }

    /// The signature algorithm's OID (encoded) and the signature bits.
    #[must_use]
    pub fn signature(&self) -> Option<(&[u8], &[u8])> {
        let [_, algorithm, signature] = Self::parse(&self.der)?;
        let oid = children(algorithm.content).first()?.encoded;
        // a BIT STRING: the first byte counts the unused bits
        Some((oid, signature.content.get(1..)?))
    }

    /// The encoded `serialNumber`.
    #[must_use]
    pub fn serial(&self) -> Option<Vec<u8>> {
        self.tbs_fields().first().map(|e| e.encoded.to_vec())
    }

    /// The encoded `issuer` name.
    #[must_use]
    pub fn issuer(&self) -> Option<Vec<u8>> {
        self.tbs_fields().get(2).map(|e| e.encoded.to_vec())
    }

    /// The encoded `subject` name.
    #[must_use]
    pub fn subject(&self) -> Option<Vec<u8>> {
        self.tbs_fields().get(4).map(|e| e.encoded.to_vec())
    }

    /// The encoded `subjectPublicKeyInfo`.
    #[must_use]
    pub fn public_key_info(&self) -> Option<Vec<u8>> {
        self.tbs_fields().get(5).map(|e| e.encoded.to_vec())
    }

    /// `IssuerAndSerialNumber` (PKCS #7).
    #[must_use]
    pub fn issuer_and_serial(&self) -> Option<Vec<u8>> {
        Some(sequence(&[&self.issuer()?, &self.serial()?]))
    }
}
