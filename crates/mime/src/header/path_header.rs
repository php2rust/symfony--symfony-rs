//! Port of Symfony\Component\Mime\Header\PathHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/PathHeader.php

use super::abstract_header::{HeaderBase, to_tokens};
use super::{HeaderBody, type_error};
use crate::address::Address;
use crate::exception::Result;

/// `PathHeader`: one address, such as `Return-Path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathHeader {
    pub(crate) base: HeaderBase,
    address: Address,
}

header_common!(PathHeader);

impl PathHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\PathHeader";

    /// `new PathHeader($name, $address)`.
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

    /// `getBodyAsString()`: `<address>`.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        let mut out = vec![b'<'];
        out.extend_from_slice(&self.address.get_encoded_address()?);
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
