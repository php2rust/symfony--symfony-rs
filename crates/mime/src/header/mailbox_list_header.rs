//! Port of Symfony\Component\Mime\Header\MailboxListHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/MailboxListHeader.php

use super::abstract_header::{HeaderBase, NeedsEncoding, to_tokens};
use super::{HeaderBody, type_error};
use crate::address::Address;
use crate::exception::Result;
use crate::group::{AddressListArg, AddressListEntry};

/// `MailboxListHeader`: a list of named addresses, such as `From`. An
/// entry is a mailbox or a named group of them (RFC 5322, 3.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxListHeader {
    pub(crate) base: HeaderBase,
    addresses: Vec<AddressListEntry>,
}

header_common!(MailboxListHeader);

impl MailboxListHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\MailboxListHeader";

    /// `new MailboxListHeader($name, $addresses)`.
    pub fn new<T: Into<AddressListEntry>>(name: &str, addresses: Vec<T>) -> Result<Self> {
        Ok(Self {
            base: HeaderBase::new(name)?,
            addresses: addresses.into_iter().map(Into::into).collect(),
        })
    }

    /// `createAddressList($addresses)`.
    pub fn create_address_list<T: Into<AddressListArg>>(
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<Vec<AddressListEntry>> {
        addresses
            .into_iter()
            .map(|address| match address.into() {
                AddressListArg::Address(address) => {
                    Address::create(address).map(AddressListEntry::Address)
                }
                AddressListArg::Group(group) => Ok(AddressListEntry::Group(group)),
            })
            .collect()
    }

    /// `setAddresses()`.
    pub fn set_addresses<T: Into<AddressListEntry>>(&mut self, addresses: Vec<T>) {
        self.addresses = addresses.into_iter().map(Into::into).collect();
    }

    /// `addAddresses()`.
    pub fn add_addresses<T: Into<AddressListEntry>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) {
        self.addresses.extend(addresses.into_iter().map(Into::into));
    }

    /// `addAddress()`.
    pub fn add_address(&mut self, address: impl Into<AddressListEntry>) {
        self.addresses.push(address.into());
    }

    /// `getAddresses()`: every mailbox, the members of the groups included.
    pub fn get_addresses(&self) -> Vec<Address> {
        let mut mailboxes = Vec::with_capacity(self.addresses.len());
        for entry in &self.addresses {
            match entry {
                AddressListEntry::Address(address) => mailboxes.push(address.clone()),
                AddressListEntry::Group(group) => {
                    mailboxes.extend_from_slice(group.get_addresses());
                }
            }
        }
        mailboxes
    }

    /// `getAddressList()`: the mailboxes and the groups.
    pub fn get_address_list(&self) -> &[AddressListEntry] {
        &self.addresses
    }

    /// `getBody()`: every mailbox.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Addresses(self.get_addresses())
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Addresses(addresses) => {
                self.set_addresses(addresses);
                Ok(())
            }
            HeaderBody::AddressList(entries) => {
                self.addresses = entries;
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
    /// (the first one's shortened by the header name), and each group as
    /// `name: address, address;`.
    pub fn get_address_strings(&self) -> Result<Vec<Vec<u8>>> {
        let mut strings: Vec<Vec<u8>> = Vec::with_capacity(self.addresses.len());
        for entry in &self.addresses {
            let shorten = strings.is_empty();
            let string = match entry {
                AddressListEntry::Address(address) => self.mailbox_string(address, shorten)?,
                AddressListEntry::Group(group) => {
                    let mut out = self.base.create_phrase(
                        NeedsEncoding::Address,
                        group.get_name(),
                        shorten,
                    )?;
                    let mailboxes = group
                        .get_addresses()
                        .iter()
                        .map(|mailbox| self.mailbox_string(mailbox, false))
                        .collect::<Result<Vec<_>>>()?;
                    out.push(b':');
                    if !mailboxes.is_empty() {
                        out.push(b' ');
                        out.extend_from_slice(&mailboxes.join(&b", "[..]));
                    }
                    out.push(b';');
                    out
                }
            };
            strings.push(string);
        }
        Ok(strings)
    }

    /// `createMailboxString()`.
    fn mailbox_string(&self, address: &Address, shorten: bool) -> Result<Vec<u8>> {
        let encoded = address.get_encoded_address()?;
        let name = address.get_name();
        if name.is_empty() {
            return Ok(encoded);
        }
        let mut out = self
            .base
            .create_phrase(NeedsEncoding::Address, name, shorten)?;
        out.extend_from_slice(b" <");
        out.extend_from_slice(&encoded);
        out.push(b'>');
        Ok(out)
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
