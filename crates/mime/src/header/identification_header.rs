//! Port of Symfony\Component\Mime\Header\IdentificationHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/IdentificationHeader.php

use super::abstract_header::{HeaderBase, to_tokens};
use super::{HeaderBody, type_error};
use crate::address::Address;
use crate::exception::Result;

/// `IdentificationHeader`: message ids, such as `Message-ID`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentificationHeader {
    pub(crate) base: HeaderBase,
    ids: Vec<Vec<u8>>,
    ids_as_addresses: Vec<Address>,
}

header_common!(IdentificationHeader);

impl IdentificationHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\IdentificationHeader";

    /// `new IdentificationHeader($name, $ids)`: each id must be an
    /// addr-spec.
    pub fn new<T: AsRef<[u8]>>(name: &str, ids: impl IntoIterator<Item = T>) -> Result<Self> {
        let mut header = Self {
            base: HeaderBase::new(name)?,
            ids: Vec::new(),
            ids_as_addresses: Vec::new(),
        };
        header.set_ids(ids)?;
        Ok(header)
    }

    /// `setId($id)` of one id.
    pub fn set_id(&mut self, id: impl AsRef<[u8]>) -> Result<()> {
        self.set_ids([id])
    }

    /// `getId()`: the first id.
    pub fn get_id(&self) -> Option<&[u8]> {
        self.ids.first().map(Vec::as_slice)
    }

    /// `setIds($ids)`.
    pub fn set_ids<T: AsRef<[u8]>>(&mut self, ids: impl IntoIterator<Item = T>) -> Result<()> {
        self.ids.clear();
        self.ids_as_addresses.clear();
        for id in ids {
            let id = id.as_ref();
            self.ids_as_addresses.push(Address::new(id, b"")?);
            self.ids.push(id.to_vec());
        }
        Ok(())
    }

    /// `$idsAsAddresses`: the ids as addresses.
    pub(crate) fn ids_as_addresses(&self) -> &[Address] {
        &self.ids_as_addresses
    }

    /// `getIds()`.
    pub fn get_ids(&self) -> &[Vec<u8>] {
        &self.ids
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Ids(self.ids.clone())
    }

    /// `setBody()`: ids (or one id as text).
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Ids(ids) => self.set_ids(ids),
            HeaderBody::Text(id) => self.set_id(id),
            other => Err(type_error(
                &format!("{}::setId()", Self::CLASS),
                "array|string",
                &other,
            )),
        }
    }

    /// `getBodyAsString()`: `<id>` for each id, space separated.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        let mut addrs = Vec::new();
        for address in &self.ids_as_addresses {
            let mut addr = vec![b'<'];
            addr.extend_from_slice(&address.to_string()?);
            addr.push(b'>');
            addrs.push(addr);
        }
        Ok(addrs.join(&b" "[..]))
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self
            .base
            .tokens_to_string(&to_tokens(&self.get_body_as_string()?)))
    }
}
