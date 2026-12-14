//! Port of Symfony\Component\Mime\Header\UnstructuredHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/UnstructuredHeader.php

use super::abstract_header::{HeaderBase, NeedsEncoding, to_tokens};
use super::{HeaderBody, type_error};
use crate::exception::Result;

/// `UnstructuredHeader`: a free text value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnstructuredHeader {
    pub(crate) base: HeaderBase,
    value: Vec<u8>,
}

header_common!(UnstructuredHeader);

impl UnstructuredHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\UnstructuredHeader";

    /// `new UnstructuredHeader($name, $value)`.
    pub fn new(name: &str, value: impl AsRef<[u8]>) -> Result<Self> {
        Ok(Self {
            base: HeaderBase::new(name)?,
            value: value.as_ref().to_vec(),
        })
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
                &format!("{}::setValue()", Self::CLASS),
                "string",
                &other,
            )),
        }
    }

    /// `getBodyAsString()`: the value, words that need it encoded.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        self.base.encode_words(NeedsEncoding::Text, &self.value, -1)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self
            .base
            .tokens_to_string(&to_tokens(&self.get_body_as_string()?)))
    }
}
