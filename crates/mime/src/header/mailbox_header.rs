//! Port of Symfony\Component\Mime\Header\MailboxHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/MailboxHeader.php

use super::abstract_header::{HeaderBase, NeedsEncoding, to_tokens};
use super::{HeaderBody, type_error};
use crate::address::Address;
use crate::exception::Result;

/// `MailboxHeader`: one named address, such as `Sender`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxHeader {
    pub(crate) base: HeaderBase,
    address: Address,
}

header_common!(MailboxHeader);

impl MailboxHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\MailboxHeader";

    /// `new MailboxHeader($name, $address)`.
    pub fn new(name: &str, address: Address) -> Result<Self> {
        Ok(Self {
            base: HeaderBase::new(name)?,
            address,
        })
    }

    /// `getAddress()`.
    pub fn get_address(&self) -> &Address {
        &self.address
    }

    /// `setAddress()`.
    pub fn set_address(&mut self, address: Address) {
        self.address = address;
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Address(self.address.clone())
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Address(address) => {
                self.address = address;
                Ok(())
            }
            other => Err(type_error(
                &format!("{}::setAddress()", Self::CLASS),
                crate::address::CLASS,
                &other,
            )),
        }
    }

    /// `getBodyAsString()`: the address, after its name as a phrase.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        let address = self.address.get_encoded_address()?;
        let name = self.address.get_name();
        if name.is_empty() || name == b"0" {
            return Ok(address);
        }
        let mut out = self
            .base
            .create_phrase(NeedsEncoding::Address, name, true)?;
        out.extend_from_slice(b" <");
        out.extend_from_slice(&address);
        out.push(b'>');
        Ok(out)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self
            .base
            .tokens_to_string(&to_tokens(&self.get_body_as_string()?)))
    }
}
