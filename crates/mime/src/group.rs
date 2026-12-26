//! Port of Symfony\Component\Mime\Group: a named group of mailboxes, as
//! defined by RFC 5322 (3.4), and the entries of an address list.
//!
//! A group is an address just like a mailbox is, so it goes wherever an
//! address list is expected (`To: undisclosed-recipients:;`). RFC 6854
//! also permits one in `From`, for limited use; `Sender` takes a single
//! mailbox only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Group.php

use std::fmt;

use crate::address::{Address, AddressArg, trim};
use crate::exception::{Class, Error, Result};

/// `Group::class`.
pub const CLASS: &str = "Symfony\\Component\\Mime\\Group";

/// `Group`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Group {
    name: Vec<u8>,
    addresses: Vec<Address>,
}

impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Group")
            .field("name", &String::from_utf8_lossy(&self.name))
            .field("addresses", &self.addresses)
            .finish()
    }
}

impl Group {
    /// `new Group($name, $addresses)`: control characters are removed from
    /// the name, which cannot be empty.
    pub fn new<T: Into<AddressArg>>(
        name: impl AsRef<[u8]>,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<Self> {
        let name: Vec<u8> = name
            .as_ref()
            .iter()
            .copied()
            .filter(|&b| !matches!(b, 0x00..=0x08 | 0x0A..=0x1F | 0x7F))
            .collect();
        let name = trim(&name).to_vec();
        if name.is_empty() {
            return Err(Error::new(
                Class::InvalidArgument,
                "A group must have a display name.",
            ));
        }
        Ok(Self {
            name,
            addresses: Address::create_array(addresses)?,
        })
    }

    /// `new Group($name)`: a group with no mailbox.
    pub fn empty(name: impl AsRef<[u8]>) -> Result<Self> {
        Self::new(name, Vec::<Address>::new())
    }

    /// A group made from stored properties, as `unserialize()` restores it
    /// (no check).
    pub(crate) fn from_raw(name: Vec<u8>, addresses: Vec<Address>) -> Self {
        Self { name, addresses }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &[u8] {
        &self.name
    }

    /// `getAddresses()`.
    pub fn get_addresses(&self) -> &[Address] {
        &self.addresses
    }
}

/// `Address|Group`: an entry of a `MailboxListHeader`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AddressListEntry {
    Address(Address),
    Group(Group),
}

impl From<Address> for AddressListEntry {
    fn from(address: Address) -> Self {
        Self::Address(address)
    }
}

impl From<Group> for AddressListEntry {
    fn from(group: Group) -> Self {
        Self::Group(group)
    }
}

/// `Address|Group|string`, as `MailboxListHeader::createAddressList()`
/// takes it.
#[derive(Debug, Clone)]
pub enum AddressListArg {
    Address(AddressArg),
    Group(Group),
}

impl<T: Into<AddressArg>> From<T> for AddressListArg {
    fn from(address: T) -> Self {
        Self::Address(address.into())
    }
}

impl From<Group> for AddressListArg {
    fn from(group: Group) -> Self {
        Self::Group(group)
    }
}

impl From<AddressListEntry> for AddressListArg {
    fn from(entry: AddressListEntry) -> Self {
        match entry {
            AddressListEntry::Address(address) => Self::Address(address.into()),
            AddressListEntry::Group(group) => Self::Group(group),
        }
    }
}
