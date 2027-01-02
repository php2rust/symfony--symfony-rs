//! Port of Symfony\Component\Validator\Constraints\Iban.php and
//! IbanValidator.php: an International Bank Account Number in the format
//! of its country, with a valid mod-97 check sum.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Iban.php Constraints/IbanValidator.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::regex::preg_match;
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Iban`.
    Iban,
    "Iban",
    "This is not a valid International Bank Account Number (IBAN).",
    [
        (
            INVALID_COUNTRY_CODE_ERROR,
            "de78ee2c-bd50-44e2-aec8-3d8228aeadb9"
        ),
        (
            INVALID_CHARACTERS_ERROR,
            "8d3d85e4-784f-4719-a5bc-d9e40d45a3a5"
        ),
        (
            CHECKSUM_FAILED_ERROR,
            "b9401321-f9bf-4dcb-83c1-f31094440795"
        ),
        (INVALID_FORMAT_ERROR, "c8d318f1-2ecc-41ba-b983-df70d225cf5a"),
        (
            NOT_SUPPORTED_COUNTRY_CODE_ERROR,
            "e2c259f3-4b46-48e6-b72e-891658158ec8"
        ),
    ]
);

/// IBAN country specific formats.
///
/// The first 2 characters from an IBAN format are the two-character ISO
/// country code. The following 2 characters represent the check digits
/// calculated from the rest of the IBAN characters. The rest are up to
/// thirty alphanumeric characters for a BBAN (Basic Bank Account Number)
/// which has a fixed length per country and, included within it, a bank
/// identifier with a fixed position and a fixed length per country.
const FORMATS: &[(&str, &str)] = &[
    // auto-generated
    ("AD", r"AD\d{2}\d{4}\d{4}[\dA-Z]{12}"),        // Andorra
    ("AE", r"AE\d{2}\d{3}\d{16}"),                  // United Arab Emirates (The)
    ("AL", r"AL\d{2}\d{8}[\dA-Z]{16}"),             // Albania
    ("AO", r"AO\d{2}\d{21}"),                       // Angola
    ("AT", r"AT\d{2}\d{5}\d{11}"),                  // Austria
    ("AZ", r"AZ\d{2}[A-Z]{4}[\dA-Z]{20}"),          // Azerbaijan
    ("BA", r"BA\d{2}\d{3}\d{3}\d{8}\d{2}"),         // Bosnia and Herzegovina
    ("BE", r"BE\d{2}\d{3}\d{7}\d{2}"),              // Belgium
    ("BF", r"BF\d{2}[\dA-Z]{2}\d{22}"),             // Burkina Faso
    ("BG", r"BG\d{2}[A-Z]{4}\d{4}\d{2}[\dA-Z]{8}"), // Bulgaria
    ("BH", r"BH\d{2}[A-Z]{4}[\dA-Z]{14}"),          // Bahrain
    ("BI", r"BI\d{2}\d{5}\d{5}\d{11}\d{2}"),        // Burundi
    ("BJ", r"BJ\d{2}[\dA-Z]{2}\d{22}"),             // Benin
    ("BR", r"BR\d{2}[\dA-Z]{8}\d{5}\d{10}[\dA-Z]{1}[\dA-Z]{1}"), // Brazil
    ("BY", r"BY\d{2}[\dA-Z]{4}\d{4}[\dA-Z]{16}"),   // Belarus
    ("CF", r"CF\d{2}\d{23}"),                       // Central African Republic
    ("CG", r"CG\d{2}\d{23}"),                       // Congo, Republic of the
    ("CH", r"CH\d{2}\d{5}[\dA-Z]{12}"),             // Switzerland
    ("CI", r"CI\d{2}[A-Z]{2}\d{22}"),               // Côte d'Ivoire
    ("CM", r"CM\d{2}\d{23}"),                       // Cameroon
    ("CR", r"CR\d{2}\d{4}\d{14}"),                  // Costa Rica
    ("CV", r"CV\d{2}\d{21}"),                       // Cabo Verde
    ("CY", r"CY\d{2}\d{3}\d{5}[\dA-Z]{16}"),        // Cyprus
    ("CZ", r"CZ\d{2}\d{4}\d{6}\d{10}"),             // Czechia
    ("DE", r"DE\d{2}\d{8}\d{10}"),                  // Germany
    ("DJ", r"DJ\d{2}\d{5}\d{5}\d{11}\d{2}"),        // Djibouti
    ("DK", r"DK\d{2}\d{4}\d{9}\d{1}"),              // Denmark
    ("DO", r"DO\d{2}[\dA-Z]{4}\d{20}"),             // Dominican Republic
    ("DZ", r"DZ\d{2}\d{22}"),                       // Algeria
    ("EE", r"EE\d{2}\d{2}\d{14}"),                  // Estonia
    ("EG", r"EG\d{2}\d{4}\d{4}\d{17}"),             // Egypt
    ("ES", r"ES\d{2}\d{4}\d{4}\d{1}\d{1}\d{10}"),   // Spain
    ("FI", r"FI\d{2}\d{3}\d{11}"),                  // Finland
    ("FK", r"FK\d{2}[A-Z]{2}\d{12}"),               // Falkland Islands (Malvinas)
    ("FO", r"FO\d{2}\d{4}\d{9}\d{1}"),              // Faroe Islands
    ("FR", r"FR\d{2}\d{5}\d{5}[\dA-Z]{11}\d{2}"),   // France
    ("GA", r"GA\d{2}\d{23}"),                       // Gabon
    ("GB", r"GB\d{2}[A-Z]{4}\d{6}\d{8}"),           // United Kingdom
    ("GE", r"GE\d{2}[A-Z]{2}\d{16}"),               // Georgia
    ("GI", r"GI\d{2}[A-Z]{4}[\dA-Z]{15}"),          // Gibraltar
    ("GL", r"GL\d{2}\d{4}\d{9}\d{1}"),              // Greenland
    ("GQ", r"GQ\d{2}\d{23}"),                       // Equatorial Guinea
    ("GR", r"GR\d{2}\d{3}\d{4}[\dA-Z]{16}"),        // Greece
    ("GT", r"GT\d{2}[\dA-Z]{4}[\dA-Z]{20}"),        // Guatemala
    ("GW", r"GW\d{2}[\dA-Z]{2}\d{19}"),             // Guinea-Bissau
    ("HN", r"HN\d{2}[A-Z]{4}\d{20}"),               // Honduras
    ("HR", r"HR\d{2}\d{7}\d{10}"),                  // Croatia
    ("HU", r"HU\d{2}\d{3}\d{4}\d{1}\d{15}\d{1}"),   // Hungary
    ("IE", r"IE\d{2}[A-Z]{4}\d{6}\d{8}"),           // Ireland
    ("IL", r"IL\d{2}\d{3}\d{3}\d{13}"),             // Israel
    ("IQ", r"IQ\d{2}[A-Z]{4}\d{3}\d{12}"),          // Iraq
    ("IR", r"IR\d{2}\d{22}"),                       // Iran
    ("IS", r"IS\d{2}\d{4}\d{2}\d{6}\d{10}"),        // Iceland
    ("IT", r"IT\d{2}[A-Z]{1}\d{5}\d{5}[\dA-Z]{12}"), // Italy
    ("JO", r"JO\d{2}[A-Z]{4}\d{4}[\dA-Z]{18}"),     // Jordan
    ("KM", r"KM\d{2}\d{23}"),                       // Comoros
    ("KW", r"KW\d{2}[A-Z]{4}[\dA-Z]{22}"),          // Kuwait
    ("KZ", r"KZ\d{2}\d{3}[\dA-Z]{13}"),             // Kazakhstan
    ("LB", r"LB\d{2}\d{4}[\dA-Z]{20}"),             // Lebanon
    ("LC", r"LC\d{2}[A-Z]{4}[\dA-Z]{24}"),          // Saint Lucia
    ("LI", r"LI\d{2}\d{5}[\dA-Z]{12}"),             // Liechtenstein
    ("LT", r"LT\d{2}\d{5}\d{11}"),                  // Lithuania
    ("LU", r"LU\d{2}\d{3}[\dA-Z]{13}"),             // Luxembourg
    ("LV", r"LV\d{2}[A-Z]{4}[\dA-Z]{13}"),          // Latvia
    ("LY", r"LY\d{2}\d{3}\d{3}\d{15}"),             // Libya
    ("MA", r"MA\d{2}\d{24}"),                       // Morocco
    ("MC", r"MC\d{2}\d{5}\d{5}[\dA-Z]{11}\d{2}"),   // Monaco
    ("MD", r"MD\d{2}[\dA-Z]{2}[\dA-Z]{18}"),        // Moldova, Republic of
    ("ME", r"ME\d{2}\d{3}\d{13}\d{2}"),             // Montenegro
    ("MG", r"MG\d{2}\d{23}"),                       // Madagascar
    ("MK", r"MK\d{2}\d{3}[\dA-Z]{10}\d{2}"),        // North Macedonia
    ("ML", r"ML\d{2}[\dA-Z]{2}\d{22}"),             // Mali
    ("MN", r"MN\d{2}\d{4}\d{12}"),                  // Mongolia
    ("MR", r"MR\d{2}\d{5}\d{5}\d{11}\d{2}"),        // Mauritania
    ("MT", r"MT\d{2}[A-Z]{4}\d{5}[\dA-Z]{18}"),     // Malta
    ("MU", r"MU\d{2}[A-Z]{4}\d{2}\d{2}\d{12}\d{3}[A-Z]{3}"), // Mauritius
    ("MZ", r"MZ\d{2}\d{21}"),                       // Mozambique
    ("NE", r"NE\d{2}[A-Z]{2}\d{22}"),               // Niger
    ("NI", r"NI\d{2}[A-Z]{4}\d{20}"),               // Nicaragua
    ("NL", r"NL\d{2}[A-Z]{4}\d{10}"),               // Netherlands (The)
    ("NO", r"NO\d{2}\d{4}\d{6}\d{1}"),              // Norway
    ("OM", r"OM\d{2}\d{3}[\dA-Z]{16}"),             // Oman
    ("PK", r"PK\d{2}[A-Z]{4}[\dA-Z]{16}"),          // Pakistan
    ("PL", r"PL\d{2}\d{8}\d{16}"),                  // Poland
    ("PS", r"PS\d{2}[A-Z]{4}[\dA-Z]{21}"),          // Palestine, State of
    ("PT", r"PT\d{2}\d{4}\d{4}\d{11}\d{2}"),        // Portugal
    ("QA", r"QA\d{2}[A-Z]{4}[\dA-Z]{21}"),          // Qatar
    ("RO", r"RO\d{2}[A-Z]{4}[\dA-Z]{16}"),          // Romania
    ("RS", r"RS\d{2}\d{3}\d{13}\d{2}"),             // Serbia
    ("RU", r"RU\d{2}\d{9}\d{5}[\dA-Z]{15}"),        // Russian Federation
    ("SA", r"SA\d{2}\d{2}[\dA-Z]{18}"),             // Saudi Arabia
    ("SC", r"SC\d{2}[A-Z]{4}\d{2}\d{2}\d{16}[A-Z]{3}"), // Seychelles
    ("SD", r"SD\d{2}\d{2}\d{12}"),                  // Sudan
    ("SE", r"SE\d{2}\d{3}\d{16}\d{1}"),             // Sweden
    ("SI", r"SI\d{2}\d{5}\d{8}\d{2}"),              // Slovenia
    ("SK", r"SK\d{2}\d{4}\d{6}\d{10}"),             // Slovakia
    ("SM", r"SM\d{2}[A-Z]{1}\d{5}\d{5}[\dA-Z]{12}"), // San Marino
    ("SN", r"SN\d{2}[A-Z]{2}\d{22}"),               // Senegal
    ("SO", r"SO\d{2}\d{4}\d{3}\d{12}"),             // Somalia
    ("ST", r"ST\d{2}\d{4}\d{4}\d{11}\d{2}"),        // Sao Tome and Principe
    ("SV", r"SV\d{2}[A-Z]{4}\d{20}"),               // El Salvador
    ("TD", r"TD\d{2}\d{23}"),                       // Chad
    ("TG", r"TG\d{2}[A-Z]{2}\d{22}"),               // Togo
    ("TL", r"TL\d{2}\d{3}\d{14}\d{2}"),             // Timor-Leste
    ("TN", r"TN\d{2}\d{2}\d{3}\d{13}\d{2}"),        // Tunisia
    ("TR", r"TR\d{2}\d{5}\d{1}[\dA-Z]{16}"),        // Turkiye
    ("UA", r"UA\d{2}\d{6}[\dA-Z]{19}"),             // Ukraine
    ("VA", r"VA\d{2}\d{3}\d{15}"),                  // Holy See
    ("VG", r"VG\d{2}[A-Z]{4}\d{16}"),               // Virgin Islands (British)
    ("XK", r"XK\d{2}\d{4}\d{10}\d{2}"),             // Kosovo
    ("YE", r"YE\d{2}[A-Z]{4}\d{4}[\dA-Z]{18}"),     // Yemen
];

/// `IbanValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IbanValidator;

impl IbanValidator {
    /// `toBigInt()`: uppercase letters become their ordinals, starting
    /// with 10 for "A"; digits stay.
    fn to_big_int(string: &[u8]) -> String {
        let mut big_int = String::new();
        for &char in string {
            if char.is_ascii_uppercase() {
                big_int.push_str(&(u32::from(char) - 55).to_string());
                continue;
            }
            big_int.push(char::from(char));
        }
        big_int
    }

    /// `bigModulo97()`: the modulo-97 of a large integer, step by step.
    fn big_modulo97(big_int: &str) -> u64 {
        let mut rest = 0;
        for part in big_int.as_bytes().chunks(7) {
            let mut number = rest.to_string();
            number.push_str(&String::from_utf8_lossy(part));
            rest = number.parse::<u64>().unwrap_or(0) % 97;
        }
        rest
    }
}

impl ConstraintValidatorInterface for IbanValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Iban>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        let violation = |context: &mut ExecutionContext, code: &str| -> Result<(), Error> {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_code(code)
                .add_violation()
        };

        // Remove spaces (regular, non-breaking, and narrow non-breaking)
        // and convert to uppercase
        let canonicalized = remove_spaces(&value.as_bytes().to_ascii_uppercase());

        // The IBAN must contain only digits and characters...
        if canonicalized.is_empty() || !canonicalized.iter().all(u8::is_ascii_alphanumeric) {
            return violation(context, Iban::INVALID_CHARACTERS_ERROR);
        }

        // ...start with a two-letter country code
        let country_code = &canonicalized[..canonicalized.len().min(2)];

        if !country_code.iter().all(u8::is_ascii_alphabetic) {
            return violation(context, Iban::INVALID_COUNTRY_CODE_ERROR);
        }

        // ...have a format available
        let Some((_, format)) = FORMATS
            .iter()
            .find(|(code, _)| code.as_bytes() == country_code)
        else {
            return violation(context, Iban::NOT_SUPPORTED_COUNTRY_CODE_ERROR);
        };

        // ...and have a valid format
        if preg_match(&format!("/^{format}$/"), &canonicalized)? != Some(true) {
            return violation(context, Iban::INVALID_FORMAT_ERROR);
        }

        // Check digits should always between 2 and 98. A ECBS document
        // (https://www.ecbs.org/Download/EBS204_V3.PDF) replicates part of
        // the ISO/IEC 7064:2003 standard as a method for generating check
        // digits in the range 02 to 98.
        let check_digits = String::from_utf8_lossy(&canonicalized[2..4])
            .parse::<u32>()
            .unwrap_or(0);
        if !(2..=98).contains(&check_digits) {
            return violation(context, Iban::CHECKSUM_FAILED_ERROR);
        }

        // Move the first four characters to the end
        // e.g. CH93 0076 2011 6238 5295 7
        //   -> 0076 2011 6238 5295 7 CH93
        let mut moved = canonicalized[4..].to_vec();
        moved.extend_from_slice(&canonicalized[..4]);

        // Convert all remaining letters to their ordinals
        // e.g. 0076 2011 6238 5295 7 CH93
        //   -> 0076 2011 6238 5295 7 121893
        let check_sum = Self::to_big_int(&moved);

        // Do a modulo-97 operation on the large integer, step by step
        if Self::big_modulo97(&check_sum) != 1 {
            return violation(context, Iban::CHECKSUM_FAILED_ERROR);
        }
        Ok(())
    }
}

/// `str_replace([' ', "\xc2\xa0", "\xe2\x80\xaf"], '', $string)`.
pub(crate) fn remove_spaces(string: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(string.len());
    let mut i = 0;
    while i < string.len() {
        let rest = &string[i..];
        if rest.starts_with(b" ") {
            i += 1;
        } else if rest.starts_with(b"\xc2\xa0") {
            i += 2;
        } else if rest.starts_with(b"\xe2\x80\xaf") {
            i += 3;
        } else {
            result.push(string[i]);
            i += 1;
        }
    }
    result
}
