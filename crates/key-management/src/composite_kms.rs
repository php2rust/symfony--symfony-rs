//! Port of Symfony\Component\KeyManagement\CompositeKms.php: a client made
//! of several, so that the loss of one of them loses nothing.
//!
//! Each member wraps each plaintext, and the first member that answers
//! reads it. A write fails when one member fails. The first member makes
//! the data keys. A retired member reads and never writes.
//!
//! The blob is `[0x01][count]`, then for each wrapping the name of the
//! member, its master key and its own blob, after their lengths on one, two
//! and four bytes. A ciphertext that is not such a frame is one that a
//! member wrote before it joined: each member is asked to read it whole.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management CompositeKms.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};

use crate::ciphertext::Ciphertext;
use crate::container::KmsContainerInterface;
use crate::data_key::DataKey;
use crate::exception::{Result, decryption_failed, invalid_argument, is_error, logic, text};
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
};

const VERSION: u8 = 1;
const MAX_NAME_BYTES: usize = 0xff;
const MAX_KEY_ID_BYTES: usize = 0xffff;

/// The wrappings of a frame by member name, in frame order.
type Wrappings = Vec<(PhpString, Ciphertext)>;

/// `final class CompositeKms`.
pub struct CompositeKms {
    clients: Arc<dyn KmsContainerInterface>,
    /// The master key of each member; without one, a member uses the key
    /// id of each call.
    members: Vec<(PhpString, Option<PhpString>)>,
    retired: Vec<PhpString>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for CompositeKms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompositeKms")
            .field("members", &self.members)
            .field("retired", &self.retired)
            .finish_non_exhaustive()
    }
}

fn check_name(name: &[u8]) -> Result<()> {
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return Err(invalid_argument(text(&[
            b"A KMS client name is between 1 and 255 bytes long to be recorded in a ciphertext, \"",
            name,
            format!("\" is {} bytes long.", name.len()).as_bytes(),
        ])));
    }
    Ok(())
}

/// The names of the retired members, checked.
fn check_retired(
    members: &[(PhpString, Option<PhpString>)],
    retired: &PhpArray,
) -> Result<Vec<PhpString>> {
    if !retired.is_list() {
        return Err(invalid_argument("Retired KMS clients are listed by name."));
    }
    let mut seen: Vec<PhpString> = Vec::new();
    for name in retired.values() {
        let Value::String(name) = name else {
            return Err(invalid_argument(format!(
                "A retired KMS client is named by a string, \"{}\" given.",
                name.debug_type()
            )));
        };
        check_name(name.as_bytes())?;
        if members.iter().any(|(member, _)| member == name) {
            return Err(invalid_argument(text(&[
                b"The KMS client \"",
                name.as_bytes(),
                b"\" cannot be both an active and a retired member.",
            ])));
        }
        if seen.contains(name) {
            return Err(invalid_argument(text(&[
                b"The retired KMS client \"",
                name.as_bytes(),
                b"\" is listed more than once.",
            ])));
        }
        seen.push(name.clone());
    }
    Ok(seen)
}

/// `implode('", "', $names)`.
fn quoted_list(names: &[&PhpString]) -> Vec<u8> {
    names
        .iter()
        .map(|name| name.as_bytes())
        .collect::<Vec<_>>()
        .join(&b"\", \""[..])
}

impl CompositeKms {
    /// `CompositeKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\CompositeKms";

    /// `new CompositeKms($clients, $members, $retired, $logger)`: `members`
    /// has the master key of each member, or null, by its name.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for members that a frame cannot record.
    pub fn new(
        clients: Arc<dyn KmsContainerInterface>,
        members: &PhpArray,
        retired: &PhpArray,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        if members.is_empty() {
            return Err(invalid_argument(
                "A composite KMS client needs at least one member.",
            ));
        }
        if members.len() > MAX_NAME_BYTES {
            return Err(invalid_argument(format!(
                "A composite KMS client has at most {MAX_NAME_BYTES} members, {} given.",
                members.len()
            )));
        }
        let members = members
            .iter()
            .map(|(name, key_id)| {
                let name = PhpString::from(Key::bytes(name).to_vec());
                check_name(name.as_bytes())?;
                Ok((name, key_id.to_php_string().filter(|_| !key_id.is_null())))
            })
            .collect::<Result<Vec<_>>>()?;
        let retired = check_retired(&members, retired)?;

        Ok(Self {
            clients,
            members,
            retired,
            logger,
        })
    }

    /// `member($name)`: a member encrypts, decrypts and makes data keys, so
    /// that it reads back all that it wraps.
    fn member(&self, name: &PhpString) -> Result<Arc<dyn DataKeyKms>> {
        let id = name.as_bytes();
        if !self.clients.has(id) {
            return Err(logic(text(&[
                b"No KMS client named \"",
                id,
                b"\" is registered on the composite client.",
            ])));
        }
        let member = self.clients.get(id)?;

        let mut backend = Arc::clone(&member);
        while let Some(traced) = backend.traced_kms() {
            backend = traced;
        }
        if backend.class() == Self::CLASS {
            return Err(logic(
                "A composite KMS client cannot be a member of another composite client.",
            ));
        }

        member.data_key_kms().ok_or_else(|| {
            logic(text(&[
                b"The KMS client \"",
                id,
                b"\" cannot be a member of a composite client: a member encrypts, decrypts and generates data keys, so that it reads back everything it wraps.",
            ]))
        })
    }

    /// `readThroughAny($ciphertext, $read)`: the active members, then the
    /// retired ones, until one answers. `read` is told whether the member
    /// wrapped the value as a data key.
    fn read_through_any<T>(
        &self,
        ciphertext: &Ciphertext,
        read: impl Fn(&dyn DataKeyKms, &Ciphertext, bool) -> Result<T>,
    ) -> Result<T> {
        let readers: Vec<&PhpString> = self
            .members
            .iter()
            .map(|(name, _)| name)
            .chain(&self.retired)
            .collect();

        let frame = parse(ciphertext.blob.as_bytes());
        let minter = frame.as_ref().and_then(|frame| frame.first());
        let wrappings: Vec<(&PhpString, &Ciphertext)> = frame.as_ref().map_or_else(
            || readers.iter().map(|name| (*name, ciphertext)).collect(),
            |frame| {
                readers
                    .iter()
                    .filter_map(|name| {
                        let (_, wrapping) = frame.iter().find(|(known, _)| known == *name)?;
                        Some((*name, wrapping))
                    })
                    .collect()
            },
        );
        if wrappings.is_empty() {
            if let Some(logger) = &self.logger {
                logger.warning(
                    "A ciphertext carries no wrapping from a member of the composite client, which reads through \"{members}\".",
                    vec![(
                        "members".to_owned(),
                        Value::string(quoted_list(&readers)).into(),
                    )],
                );
            }
            return Err(decryption_failed(None));
        }

        let mut failure = None;
        let mut unregistered = Vec::new();
        for (name, wrapping) in wrappings {
            if !self.clients.has(name.as_bytes()) {
                unregistered.push(name);
                continue;
            }
            let member = self.member(name)?;
            let listed = minter.is_none_or(|(minter, _)| minter == name);
            match read(&*member, wrapping, listed) {
                Err(e) if !is_error(&e) => {
                    if let Some(logger) = &self.logger {
                        logger.warning(
                            "The KMS client \"{client}\" failed to read a wrapping, the next member is asked.",
                            vec![
                                ("client".to_owned(), Value::String(name.clone()).into()),
                                (
                                    "exception".to_owned(),
                                    ContextValue::Exception(Arc::new(e.clone())),
                                ),
                            ],
                        );
                    }
                    failure.get_or_insert(e);
                }
                result => return result,
            }
        }

        Err(failure.unwrap_or_else(|| {
            logic(text(&[
                b"None of the KMS clients that wrapped the ciphertext (\"",
                &quoted_list(&unregistered),
                b"\") is registered on the composite client.",
            ]))
        }))
    }

    /// The master key of a member for a call that names `key_id`.
    fn key_id<'a>(member: Option<&'a PhpString>, key_id: &'a [u8]) -> &'a [u8] {
        member.map_or(key_id, PhpString::as_bytes)
    }

    /// Lets the first member wrap with `first` and the others encrypt.
    fn wrap_by_all(
        &self,
        key_id: &[u8],
        plaintext: &[u8],
        aad: &[u8],
        first: impl FnOnce(&PhpString, &[u8]) -> Result<Ciphertext>,
    ) -> Result<Ciphertext> {
        let mut first = Some(first);
        let mut wrappings = Vec::with_capacity(self.members.len());
        for (name, member_key_id) in &self.members {
            let member_key_id = Self::key_id(member_key_id.as_ref(), key_id);
            let wrapping = match first.take() {
                Some(first) => first(name, member_key_id)?,
                None => self.member(name)?.encrypt(member_key_id, plaintext, aad)?,
            };
            wrappings.push((name.clone(), wrapping));
        }
        Ok(Ciphertext::new(frame(&wrappings)?, key_id))
    }
}

impl EncrypterInterface for CompositeKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.wrap_by_all(key_id, plaintext, aad, |name, member_key_id| {
            self.member(name)?.encrypt(member_key_id, plaintext, aad)
        })
    }
}

impl DecrypterInterface for CompositeKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.read_through_any(ciphertext, |member, wrapping, _| {
            member.decrypt(wrapping, aad)
        })
    }
}

impl DataKeyGeneratorInterface for CompositeKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        // A composite client has at least one member.
        let Some((first, first_key_id)) = self.members.first() else {
            return Err(invalid_argument(
                "A composite KMS client needs at least one member.",
            ));
        };
        let first_key_id = Self::key_id(first_key_id.as_ref(), key_id);
        let data_key = self
            .member(first)?
            .generate_data_key(first_key_id, length, aad)?;

        data_key.use_key(|plaintext| {
            let wrapped =
                self.wrap_by_all(key_id, plaintext, aad, |_, _| Ok(data_key.wrapped.clone()))?;
            Ok(DataKey::new(plaintext, wrapped))
        })
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.wrap_by_all(key_id, data_key, aad, |name, member_key_id| {
            self.member(name)?
                .wrap_data_key(member_key_id, data_key, aad)
        })
    }

    /// The operation that wrote a wrapping reads it: the first wrapping of
    /// a frame is a wrapped data key, the others are encrypted values.
    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.read_through_any(wrapped, |member, wrapping, listed| {
            if !listed {
                return Ok(DataKey::new(
                    member.decrypt(wrapping, aad)?,
                    wrapped.clone(),
                ));
            }
            member
                .unwrap_data_key(wrapping, aad)?
                .use_key(|plaintext| Ok(DataKey::new(plaintext, wrapped.clone())))
        })
    }
}

impl KmsInterface for CompositeKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

/// `frame($wrappings)`.
fn frame(wrappings: &Wrappings) -> Result<Vec<u8>> {
    // The constructor limits the count and the names to 255.
    let short = |length: usize| u8::try_from(length).unwrap_or(u8::MAX);
    let mut blob = vec![VERSION, short(wrappings.len())];
    for (name, wrapping) in wrappings {
        let (name, key_id, wrapped) = (
            name.as_bytes(),
            wrapping.key_id.as_bytes(),
            wrapping.blob.as_bytes(),
        );
        let Ok(key_id_length) = u16::try_from(key_id.len()) else {
            return Err(invalid_argument(text(&[
                b"The master key id of the KMS client \"",
                name,
                format!(
                    "\" is too long to be recorded in a ciphertext: max {MAX_KEY_ID_BYTES} bytes, {} given.",
                    key_id.len()
                )
                .as_bytes(),
            ])));
        };
        blob.push(short(name.len()));
        blob.extend_from_slice(name);
        blob.extend_from_slice(&key_id_length.to_be_bytes());
        blob.extend_from_slice(key_id);
        // `pack('N')` keeps the lower 32 bits.
        #[expect(clippy::cast_possible_truncation, reason = "pack('N', strlen($blob))")]
        blob.extend_from_slice(&(wrapped.len() as u32).to_be_bytes());
        blob.extend_from_slice(wrapped);
    }
    Ok(blob)
}

/// `parse($ciphertext)`: `None` for a blob that is not a frame.
fn parse(blob: &[u8]) -> Option<Wrappings> {
    let (&[version, count], mut rest) = blob.split_first_chunk()?;
    if version != VERSION {
        return None;
    }
    let mut wrappings = Wrappings::new();
    for _ in 0..count {
        let name = read(&mut rest, 1)?;
        let key_id = read(&mut rest, 2)?;
        let wrapped = read(&mut rest, 4)?;
        if name.is_empty() {
            return None;
        }
        let wrapping = Ciphertext::new(wrapped, key_id);
        match wrappings
            .iter_mut()
            .find(|(known, _)| known.as_bytes() == name)
        {
            Some((_, slot)) => *slot = wrapping,
            None => wrappings.push((PhpString::from(name), wrapping)),
        }
    }
    (rest.is_empty() && !wrappings.is_empty()).then_some(wrappings)
}

/// `read($blob, &$offset, $length, $lengthBytes)`: the next field, after
/// its big-endian length.
fn read<'a>(rest: &mut &'a [u8], length_bytes: usize) -> Option<&'a [u8]> {
    let (length, tail) = rest.split_at_checked(length_bytes)?;
    let length = length
        .iter()
        .fold(0, |length, byte| (length << 8) | usize::from(*byte));
    let (field, tail) = tail.split_at_checked(length)?;
    *rest = tail;
    Some(field)
}
