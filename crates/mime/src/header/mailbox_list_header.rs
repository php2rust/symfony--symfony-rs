//! Port of Symfony\Component\Mime\Header\MailboxListHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/MailboxListHeader.php

use super::abstract_header::{HeaderBase, NeedsEncoding, to_tokens};
use super::{HeaderBody, type_error};
use crate::address::Address;
use crate::exception::Result;

/// `MailboxListHeader`: a list of named addresses, such as `From`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxListHeader {
    pub(crate) base: HeaderBase,
    addresses: Vec<Address>,
}

header_common!(MailboxListHeader);

impl MailboxListHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\MailboxListHeader";

    /// `new MailboxListHeader($name, $addresses)`.
    pub fn new(name: &str, addresses: Vec<Address>) -> Result<Self> {
        Ok(Self {
            base: HeaderBase::new(name)?,
            addresses,
        })
    }

    /// `setAddresses()`.
    pub fn set_addresses(&mut self, addresses: Vec<Address>) {
        self.addresses = addresses;
    }

    /// `addAddresses()`.
    pub fn add_addresses(&mut self, addresses: impl IntoIterator<Item = Address>) {
        self.addresses.extend(addresses);
    }

    /// `addAddress()`.
    pub fn add_address(&mut self, address: Address) {
        self.addresses.push(address);
    }

    /// `getAddresses()`.
    pub fn get_addresses(&self) -> &[Address] {
        &self.addresses
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Addresses(self.addresses.clone())
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Addresses(addresses) => {
                self.addresses = addresses;
                Ok(())
            }
            other => Err(type_error(
                &format!("{}::setAddresses()", Self::CLASS),
                "array",
                &other,
            )),
        }
    }

    /// `getAddressStrings()`: each address, after its name as a phrase
    /// (the first one's shortened by the header name).
    pub fn get_address_strings(&self) -> Result<Vec<Vec<u8>>> {
        let mut strings: Vec<Vec<u8>> = Vec::new();
        for address in &self.addresses {
            let encoded = address.get_encoded_address()?;
            let name = address.get_name();
            let string = if name.is_empty() || name == b"0" {
                encoded
            } else {
                let mut out =
                    self.base
                        .create_phrase(NeedsEncoding::Address, name, strings.is_empty())?;
                out.extend_from_slice(b" <");
                out.extend_from_slice(&encoded);
                out.push(b'>');
                out
            };
            strings.push(string);
        }
        Ok(strings)
    }

    /// `getBodyAsString()`.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        Ok(self.get_address_strings()?.join(&b", "[..]))
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self
            .base
            .tokens_to_string(&to_tokens(&self.get_body_as_string()?)))
    }
}
