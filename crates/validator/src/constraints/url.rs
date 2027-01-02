//! Port of Symfony\Component\Validator\Constraints\Url.php and
//! UrlValidator.php: a URL with one of the allowed protocols and, by
//! default, a host with a top-level domain.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Url.php Constraints/UrlValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, net, url};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::regex::preg_match;
use crate::constraints::{ClassName, Common, Names, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Url(...)`. `protocols` is
/// `array|string`.
#[derive(Debug, Clone, Default)]
pub struct UrlOptions {
    pub message: Option<String>,
    pub protocols: Option<Names>,
    pub relative_protocol: Option<bool>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
    pub require_tld: Option<bool>,
    pub tld_message: Option<String>,
}

/// `Url`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the constraint's public options, as upstream has them"
)]
pub struct Url {
    pub base: ConstraintBase,
    pub message: String,
    pub tld_message: String,
    pub protocols: Vec<String>,
    pub relative_protocol: bool,
    pub require_tld: bool,
    pub normalizer: Option<Normalizer>,
}

impl Url {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Url";
    pub const INVALID_URL_ERROR: &'static str = "57c2f299-1154-4870-89bb-ef3b1f5ad229";
    pub const MISSING_TLD_ERROR: &'static str = "8a5d387f-0716-46b4-844b-67367faf435a";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_URL_ERROR, "INVALID_URL_ERROR"),
        (Self::MISSING_TLD_ERROR, "MISSING_TLD_ERROR"),
    ];

    /// `new Url(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: UrlOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid URL.".to_owned()),
            tld_message: options
                .tld_message
                .unwrap_or_else(|| "This URL is missing a top-level domain.".to_owned()),
            protocols: options.protocols.map_or_else(
                || vec!["http".to_owned(), "https".to_owned()],
                |protocols| protocols.as_slice().to_vec(),
            ),
            relative_protocol: options.relative_protocol.unwrap_or(false),
            require_tld: options.require_tld.unwrap_or(true),
            normalizer: options.normalizer,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("tldMessage", Value::from(self.tld_message.as_str()));
        properties.insert("protocols", Names::Many(self.protocols.clone()).to_value());
        properties.insert("relativeProtocol", Value::Bool(self.relative_protocol));
        properties.insert("requireTld", Value::Bool(self.require_tld));
        properties.insert(
            "normalizer",
            self.normalizer
                .as_ref()
                .and_then(Normalizer::name)
                .map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Url {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Url {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `UrlValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UrlValidator;

impl UrlValidator {
    /// `PATTERN`, a `sprintf()` format: `%s` is the protocols.
    pub const PATTERN: &'static str = r"{^
    (%s)://                                 # protocol
    ((?:[\pL\pN\-._~!$&'()*+,;=]|%%[0-9A-Fa-f]{2})++(?::(?:[:\pL\pN\-._~!$&'()*+,;=]|%%[0-9A-Fa-f]{2})*+)?@)?  # basic auth
    (
        (?:
            (?:
                (?:(?:[\pL\pN\pM\-\_]|[^\PS<>^`|])++\.)+  # symbols are allowed, except the ones that are invalid in a host
                (?:
                    (?:xn--[a-z0-9-]++)     # punycode in tld
                    |
                    (?:[\pL\pN\pM]++)       # no punycode in tld
                )
            )                               # a multi-level domain name
                |
            [a-z0-9\-\_]++                  # a single-level domain name
        )\.?
            |                               # or
        \d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}  # an IP address
            |                               # or
        \[
            (?:(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){6})(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:::(?:(?:(?:[0-9a-f]{1,4})):){5})(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:[0-9a-f]{1,4})))?::(?:(?:(?:[0-9a-f]{1,4})):){4})(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,1}(?:(?:[0-9a-f]{1,4})))?::(?:(?:(?:[0-9a-f]{1,4})):){3})(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,2}(?:(?:[0-9a-f]{1,4})))?::(?:(?:(?:[0-9a-f]{1,4})):){2})(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,3}(?:(?:[0-9a-f]{1,4})))?::(?:(?:[0-9a-f]{1,4})):)(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,4}(?:(?:[0-9a-f]{1,4})))?::)(?:(?:(?:(?:(?:[0-9a-f]{1,4})):(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9]))\.){3}(?:(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])))))))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,5}(?:(?:[0-9a-f]{1,4})))?::)(?:(?:[0-9a-f]{1,4})))|(?:(?:(?:(?:(?:(?:[0-9a-f]{1,4})):){0,6}(?:(?:[0-9a-f]{1,4})))?::))))
        \]  # an IPv6 address
    )
    (:[0-9]+)?                              # a port (optional)
    (?:/ (?:[\pL\pN\pS\pM\-._~!$&'()*+,;=:@]++|%%[0-9A-Fa-f]{2})*+ )*+    # a path
    (?:\? (?:[\pL\pN\pM\-._~!$&'()*+,;=:@/?[\]]++|%%[0-9A-Fa-f]{2})*+ )?  # a query (optional)
    (?:\# (?:[\pL\pN\pM\-._~!$&'()*+,;=:@/?\#]++|%%[0-9A-Fa-f]{2})*+ )?   # a fragment (optional)
$}ixuD";

    /// `sprintf($pattern, $protocols)`: `%s` is the protocols and `%%` a
    /// `%`.
    fn sprintf(pattern: &str, protocols: &str) -> String {
        let mut result = String::with_capacity(pattern.len());
        let mut rest = pattern;
        while let Some(at) = rest.find('%') {
            result.push_str(&rest[..at]);
            match rest.as_bytes().get(at + 1) {
                Some(b's') => result.push_str(protocols),
                Some(b'%') => result.push('%'),
                _ => {}
            }
            rest = rest.get(at + 2..).unwrap_or("");
        }
        result.push_str(rest);
        result
    }
}

impl ConstraintValidatorInterface for UrlValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Url>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        if value.is_empty() {
            return Ok(());
        }

        if let Some(normalizer) = &constraint.normalizer {
            value = normalizer.call(&value)?.to_php_string().unwrap_or_default();
        }

        let protocols = if constraint.protocols == ["*"] {
            // Use RFC 3986 compliant scheme pattern:
            // scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )
            "[a-zA-Z][a-zA-Z0-9+.-]*".to_owned()
        } else {
            constraint.protocols.join("|")
        };
        let pattern = if constraint.relative_protocol {
            Self::PATTERN.replace("(%s):", "(?:(%s):)?")
        } else {
            Self::PATTERN.to_owned()
        };
        let pattern = Self::sprintf(&pattern, &protocols);

        let formatted = format_value(&Value::String(value.clone()), Format::NONE);
        if preg_match(&pattern, value.as_bytes())? != Some(true) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", formatted)
                .set_code(Url::INVALID_URL_ERROR)
                .add_violation()?;
            return Ok(());
        }

        if constraint.require_tld {
            let url_host = url::parse_url(value.as_bytes())
                .and_then(|parts| parts.host)
                .unwrap_or_default();
            // the host of URLs with a TLD must include at least a '.' (but
            // it can't be an IP address like '127.0.0.1')
            if !url_host.contains(&b'.') || net::validate_ip(&url_host, false, false) {
                context
                    .build_violation(constraint.tld_message.as_str())?
                    .set_parameter("{{ value }}", formatted)
                    .set_code(Url::MISSING_TLD_ERROR)
                    .add_violation()?;
            }
        }
        Ok(())
    }
}
