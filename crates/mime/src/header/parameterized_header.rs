//! Port of Symfony\Component\Mime\Header\ParameterizedHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/ParameterizedHeader.php

use php2rs_compatibility_tools::value::Key;

use super::abstract_header::{
    HeaderBase, NeedsEncoding, generate_token_lines, split_crlf, to_tokens,
};
use super::{HeaderBody, type_error};
use crate::encoder::{EncoderInterface, Rfc2231Encoder};
use crate::exception::{Class, Error, Result};

/// `ParameterizedHeader`: a value with `; name=value` parameters, such as
/// `Content-Type` and `Content-Disposition`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterizedHeader {
    pub(crate) base: HeaderBase,
    value: Vec<u8>,
    /// `$encoder`: an `Rfc2231Encoder` unless the header is `Content-Type`.
    rfc2231: bool,
    /// `$parameters`, in PHP array order.
    parameters: Vec<(String, Option<Vec<u8>>)>,
}

header_common!(ParameterizedHeader);

/// `TOKEN_REGEX` (RFC 2231's token) on the whole string.
fn is_token(value: &[u8]) -> bool {
    !value.is_empty()
        && value.iter().all(|&c| {
            matches!(c,
                0x21 | 0x23..=0x27 | 0x2A | 0x2B | 0x2D | 0x2E | 0x30..=0x39 | 0x41..=0x5A | 0x5E..=0x7E)
        })
}

/// `addcslashes($value, '"\\')`.
fn add_slashes(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len() + 2);
    for &c in value {
        if c == b'"' || c == b'\\' {
            out.push(b'\\');
        }
        out.push(c);
    }
    out
}

impl ParameterizedHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\ParameterizedHeader";

    /// `TOKEN_REGEX`.
    pub const TOKEN_REGEX: &'static str =
        "(?:[\\x21\\x23-\\x27\\x2A\\x2B\\x2D\\x2E\\x30-\\x39\\x41-\\x5A\\x5E-\\x7E]+)";

    /// `new ParameterizedHeader($name, $value, $parameters)`.
    pub fn new<K, V>(
        name: &str,
        value: impl AsRef<[u8]>,
        parameters: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Result<Self>
    where
        K: AsRef<str>,
        V: AsRef<[u8]>,
    {
        let mut header = Self {
            base: HeaderBase::new(name)?,
            value: value.as_ref().to_vec(),
            rfc2231: false,
            parameters: Vec::new(),
        };
        for (k, v) in parameters {
            header.set_parameter(k.as_ref(), v.as_ref().map(AsRef::as_ref))?;
        }
        header.rfc2231 = !name.eq_ignore_ascii_case("content-type");
        Ok(header)
    }

    /// `getValue()`.
    pub fn get_value(&self) -> &[u8] {
        &self.value
    }

    /// `setValue()`.
    pub fn set_value(&mut self, value: impl AsRef<[u8]>) {
        self.value = value.as_ref().to_vec();
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Text(self.value.clone())
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Text(value) => {
                self.value = value;
                Ok(())
            }
            other => Err(type_error(
                &format!("{}::setValue()", super::UnstructuredHeader::CLASS),
                "string",
                &other,
            )),
        }
    }

    /// `setParameter()`: `array_merge($parameters, [$parameter => $value])`,
    /// so a new name goes last and a known one keeps its place, but a name
    /// that is a PHP integer key (`"5"`) is appended and every such key is
    /// numbered again from 0, as `array_merge()` does.
    pub fn set_parameter(&mut self, parameter: &str, value: Option<&[u8]>) -> Result<()> {
        let value = value.map(<[u8]>::to_vec);
        let mut parameters: Vec<(String, Option<Vec<u8>>)> = Vec::new();
        let mut next = 0_u64;
        for (k, v) in self
            .parameters
            .iter()
            .cloned()
            .chain(std::iter::once((parameter.to_owned(), value)))
        {
            if let Key::Int(_) = Key::from_bytes(k.as_bytes()) {
                parameters.push((next.to_string(), v));
                next += 1;
            } else if let Some(slot) = parameters.iter_mut().find(|(n, _)| *n == k) {
                slot.1 = v;
            } else {
                parameters.push((k, v));
            }
        }
        self.set_parameters(parameters)
    }

    /// `getParameter()`: `''` for an unknown or null parameter.
    pub fn get_parameter(&self, parameter: &str) -> Vec<u8> {
        self.parameters
            .iter()
            .find(|(k, _)| k == parameter)
            .and_then(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// `setParameters()`: refuses a name that is not an RFC 2231 token.
    pub fn set_parameters<K, V>(
        &mut self,
        parameters: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Result<()>
    where
        K: AsRef<str>,
        V: AsRef<[u8]>,
    {
        let parameters: Vec<(String, Option<Vec<u8>>)> = parameters
            .into_iter()
            .map(|(k, v)| (k.as_ref().to_owned(), v.map(|v| v.as_ref().to_vec())))
            .collect();
        for (k, _) in &parameters {
            if !is_token(k.as_bytes()) {
                return Err(Error::new(
                    Class::RfcCompliance,
                    format!("The parameter name \"{k}\" contains non-token characters."),
                ));
            }
        }
        self.parameters = parameters;
        Ok(())
    }

    /// `getParameters()`.
    pub fn get_parameters(&self) -> &[(String, Option<Vec<u8>>)] {
        &self.parameters
    }

    /// `parent::getBodyAsString()`.
    fn value_as_string(&self) -> Result<Vec<u8>> {
        self.base.encode_words(NeedsEncoding::Text, &self.value, -1)
    }

    /// `getBodyAsString()`: the value, then `; name=value` per parameter.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        let mut body = self.value_as_string()?;
        for (name, value) in &self.parameters {
            if let Some(value) = value {
                body.extend_from_slice(b"; ");
                body.extend_from_slice(&self.create_parameter(name, value)?);
            }
        }
        Ok(body)
    }

    /// `toTokens()`.
    fn tokens(&self) -> Result<Vec<Vec<u8>>> {
        let mut tokens = to_tokens(&self.value_as_string()?);
        for (name, value) in &self.parameters {
            if let Some(value) = value {
                if let Some(last) = tokens.last_mut() {
                    last.push(b';');
                } else {
                    // PHP's `$tokens[-1] .= ';'` on an empty list.
                    tokens.push(b";".to_vec());
                }
                let mut param = b" ".to_vec();
                param.extend_from_slice(&self.create_parameter(name, value)?);
                tokens.extend(generate_token_lines(&param));
            }
        }
        Ok(tokens)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self.base.tokens_to_string(&self.tokens()?))
    }

    fn is_form_data(&self) -> bool {
        self.value == b"form-data" && self.base.name().eq_ignore_ascii_case("content-disposition")
    }

    fn charset_and_language(&self) -> Vec<u8> {
        format!(
            "{}'{}'",
            self.base.charset(),
            self.base.language().unwrap_or_default()
        )
        .into_bytes()
    }

    /// `createParameter($name, $value)`: an RFC 2047 (or RFC 2231) header
    /// parameter.
    fn create_parameter(&self, name: &str, orig_value: &[u8]) -> Result<Vec<u8>> {
        let len = |s: usize| i64::try_from(s).unwrap_or(i64::MAX);
        let mut value = orig_value.to_vec();
        let mut encoded = false;
        let mut max_value_length = self.base.max_line_length() - len(name.len() + 7) - 1;
        let mut first_line_offset = 0;

        if !is_token(&value) {
            if !value.iter().all(|&c| (0x20..=0x7e).contains(&c)) {
                encoded = true;
                max_value_length = self.base.max_line_length() - len(name.len() + 8) - 1;
                first_line_offset = len(self.charset_and_language().len());
            }

            if (name == "name" || name == "filename")
                && self.is_form_data()
                && std::str::from_utf8(&value).is_ok()
            {
                let escaped = crate::php::str_replace(
                    &value,
                    &[(b"\"", b"%22"), (b"\r", b"%0D"), (b"\n", b"%0A")],
                );
                if len(escaped.len()) <= max_value_length {
                    let mut out = format!("{name}=\"").into_bytes();
                    out.extend_from_slice(&escaped);
                    out.push(b'"');
                    return Ok(out);
                }
                value = orig_value.to_vec();
            }
        }

        if encoded || len(value.len()) > max_value_length {
            if self.rfc2231 {
                value = Rfc2231Encoder.encode_string(
                    orig_value,
                    Some(self.base.charset()),
                    first_line_offset,
                    max_value_length,
                )?;
            } else {
                value = self.base.token_as_encoded_word(orig_value, 0)?;
                encoded = false;
            }
        }

        let value_lines = if self.rfc2231 {
            split_crlf(&value)
        } else {
            vec![value]
        };

        if value_lines.len() > 1 {
            let mut param_lines = Vec::with_capacity(value_lines.len());
            for (i, line) in value_lines.iter().enumerate() {
                let mut param = format!("{name}*{i}").into_bytes();
                param.extend_from_slice(&self.end_of_parameter_value(line, true, i == 0));
                param_lines.push(param);
            }
            return Ok(param_lines.join(&b";\r\n "[..]));
        }

        let mut out = name.as_bytes().to_vec();
        let first = value_lines.first().map_or(&[][..], Vec::as_slice);
        out.extend_from_slice(&self.end_of_parameter_value(first, encoded, true));
        Ok(out)
    }

    /// `getEndOfParameterValue()`: the parameter value from the `=` on.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "getEndOfParameterValue()'s parameters"
    )]
    fn end_of_parameter_value(&self, value: &[u8], encoded: bool, first_line: bool) -> Vec<u8> {
        let value = if self.is_form_data() || !is_token(value) {
            let mut quoted = b"\"".to_vec();
            quoted.extend_from_slice(&add_slashes(value));
            quoted.push(b'"');
            quoted
        } else {
            value.to_vec()
        };
        let mut out = if encoded {
            let mut prepend = b"*=".to_vec();
            if first_line {
                prepend.extend_from_slice(&self.charset_and_language());
            }
            prepend
        } else {
            b"=".to_vec()
        };
        out.extend_from_slice(&value);
        out
    }
}
