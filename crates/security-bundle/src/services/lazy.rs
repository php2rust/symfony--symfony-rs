//! The iterables of the security services, read as PHP reads them: an
//! element is made when the code that iterates reaches it, not when the
//! service that holds the iterable is made. A voter of the access
//! decision manager ([`LazyVoter`]), a user provider of the context
//! listener ([`LazyUserProvider`]) and the listeners of a firewall
//! context ([`listener_factory`]) are made from the container's
//! `RewindableGenerator` (or a plain array) only when they are used.
//!
//! Upstream: none

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::services::arc_of;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter_interface::{
    CacheableVoterInterface, Vote, VoterInterface,
};
use symfony_security_core::user::UserRef;
use symfony_security_core::user::chain_user_provider::ChainUserProvider;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_http::firewall::FirewallListenerInterface;

use super::{listener_of, user_provider_of, voter_of};
use crate::security::firewall_context::ListenerFactory;

/// An `iterable` argument: the container's generator or an array.
#[derive(Clone)]
pub enum Iterable {
    /// A `RewindableGenerator` (an `!iterator` or `!tagged_iterator`).
    Generator(Arc<RewindableGenerator>),
    /// An array.
    Array(Vec<Value>),
}

impl Iterable {
    /// The iterable a value is, if it is one.
    pub fn of(value: &Value) -> Option<Self> {
        match value {
            Value::Array(array) => Some(Self::Array(array.values().cloned().collect())),
            Value::Object(_) => arc_of::<RewindableGenerator>(value).map(Self::Generator),
            _ => None,
        }
    }

    /// `\count($iterable)`.
    ///
    /// # Errors
    ///
    /// What the generator's count callable throws.
    pub fn count(&self) -> Result<usize, DiError> {
        match self {
            Self::Generator(generator) => {
                Ok(usize::try_from(generator.count()?).unwrap_or_default())
            }
            Self::Array(values) => Ok(values.len()),
        }
    }

    /// The element at `index`: the generator makes those before it too
    /// (which, as shared services, it made already).
    ///
    /// # Errors
    ///
    /// What making the element throws, or `index` past the end.
    pub fn nth(&self, index: usize) -> Result<Value, DiError> {
        let missing = || {
            DiError::new(
                ErrorKind::Other("OutOfBoundsException".to_owned()),
                format!("The iterable has no element {index}."),
            )
        };
        match self {
            Self::Generator(generator) => match generator.get_iterator().nth(index) {
                Some(element) => element.map(|(_, value)| value),
                None => Err(missing()),
            },
            Self::Array(values) => values.get(index).cloned().ok_or_else(missing),
        }
    }

    /// Every element, made in order.
    ///
    /// # Errors
    ///
    /// What making an element throws.
    pub fn values(&self) -> Result<Vec<Value>, DiError> {
        match self {
            Self::Generator(generator) => generator
                .get_iterator()
                .map(|element| element.map(|(_, value)| value))
                .collect(),
            Self::Array(values) => Ok(values.clone()),
        }
    }
}

/// A container error as a security exception: its class and message.
fn security_error(e: &DiError) -> Error {
    Error::php(&e.class(), e.to_string())
}

/// The element `index` of an iterable, made once, as `T`.
struct Element<T: ?Sized> {
    iterable: Iterable,
    index: usize,
    of: fn(&Value) -> Option<Arc<T>>,
    expected: &'static str,
    made: OnceLock<Result<Arc<T>, Error>>,
}

impl<T: ?Sized> Element<T> {
    fn get(&self) -> &Result<Arc<T>, Error> {
        self.made.get_or_init(|| {
            let value = self
                .iterable
                .nth(self.index)
                .map_err(|e| security_error(&e))?;
            (self.of)(&value).ok_or_else(|| {
                Error::php(
                    "TypeError",
                    format!("{} expected, {} given", self.expected, value.debug_type()),
                )
            })
        })
    }
}

/// A voter of an access decision manager's iterable, made when the
/// manager first asks it.
pub struct LazyVoter(Element<dyn VoterInterface>);

impl LazyVoter {
    /// The voters of `iterable`, one per element.
    ///
    /// # Errors
    ///
    /// What the iterable's count throws.
    pub fn all(iterable: &Iterable) -> Result<Vec<Box<dyn VoterInterface>>, DiError> {
        Ok((0..iterable.count()?)
            .map(|index| {
                Box::new(Self(Element {
                    iterable: iterable.clone(),
                    index,
                    of: voter_of,
                    expected: "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface",
                    made: OnceLock::new(),
                })) as Box<dyn VoterInterface>
            })
            .collect())
    }
}

impl VoterInterface for LazyVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        match self.0.get() {
            Ok(voter) => voter.vote(token, subject, attributes, vote),
            Err(e) => Err(e.clone()),
        }
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        self.0.get().as_ref().ok()?.as_cacheable()
    }

    fn name(&self) -> String {
        self.0
            .get()
            .as_ref()
            .map_or_else(|_| String::new(), |voter| voter.name())
    }
}

/// A user provider of the context listener's iterable, made when the
/// listener first asks it.
pub struct LazyUserProvider(Element<dyn UserProviderInterface>);

impl LazyUserProvider {
    /// The user providers of `iterable`, one per element.
    ///
    /// # Errors
    ///
    /// What the iterable's count throws.
    pub fn all(iterable: &Iterable) -> Result<Vec<Arc<dyn UserProviderInterface>>, DiError> {
        Ok((0..iterable.count()?)
            .map(|index| {
                Arc::new(Self(Element {
                    iterable: iterable.clone(),
                    index,
                    of: user_provider_of,
                    expected: "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
                    made: OnceLock::new(),
                })) as Arc<dyn UserProviderInterface>
            })
            .collect())
    }
}

impl UserProviderInterface for LazyUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        match self.0.get() {
            Ok(provider) => provider.refresh_user(user),
            Err(e) => Err(e.clone()),
        }
    }

    fn supports_class(&self, class: &str) -> bool {
        self.0
            .get()
            .as_ref()
            .is_ok_and(|provider| provider.supports_class(class))
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        match self.0.get() {
            Ok(provider) => provider.load_user_by_identifier(identifier),
            Err(e) => Err(e.clone()),
        }
    }

    fn class(&self) -> &'static str {
        self.0.get().as_ref().map_or(
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
            |provider| provider.class(),
        )
    }
}

/// `ChainUserProvider` over an iterable of user providers: the iterable
/// is read when the chain is first used (its count cannot be read while
/// the chain is being made), each provider when the chain first asks it.
pub struct LazyChainUserProvider {
    providers: Iterable,
    chain: OnceLock<Result<ChainUserProvider, Error>>,
}

impl LazyChainUserProvider {
    /// The chain of the providers of `providers`.
    pub const fn new(providers: Iterable) -> Self {
        Self {
            providers,
            chain: OnceLock::new(),
        }
    }

    fn chain(&self) -> &Result<ChainUserProvider, Error> {
        self.chain.get_or_init(|| {
            LazyUserProvider::all(&self.providers)
                .map(ChainUserProvider::new)
                .map_err(|e| security_error(&e))
        })
    }
}

impl UserProviderInterface for LazyChainUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        match self.chain() {
            Ok(chain) => chain.refresh_user(user),
            Err(e) => Err(e.clone()),
        }
    }

    fn supports_class(&self, class: &str) -> bool {
        self.chain()
            .as_ref()
            .is_ok_and(|chain| chain.supports_class(class))
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        match self.chain() {
            Ok(chain) => chain.load_user_by_identifier(identifier),
            Err(e) => Err(e.clone()),
        }
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider"
    }

    fn as_password_upgrader(
        &self,
    ) -> Option<
        &dyn symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface,
    > {
        self.chain().as_ref().ok()?.as_password_upgrader()
    }

    fn as_attributes_based(
        &self,
    ) -> Option<
        &dyn symfony_security_core::user::user_provider_interface::AttributesBasedUserProviderInterface,
    >{
        self.chain().as_ref().ok()?.as_attributes_based()
    }
}

/// The listeners of a firewall context's iterable, made each time the
/// context reads them.
pub fn listener_factory(iterable: Iterable) -> Arc<ListenerFactory> {
    Arc::new(
        move || -> Result<Vec<Arc<dyn FirewallListenerInterface>>, Throwable> {
            iterable
            .values()
            .map_err(|e| Arc::new(e) as Throwable)?
            .iter()
            .map(|value| {
                listener_of(value).ok_or_else(|| {
                    Arc::new(DiError::new(
                        ErrorKind::Other("TypeError".to_owned()),
                        format!(
                            "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface expected, {} given",
                            value.debug_type()
                        ),
                    )) as Throwable
                })
            })
            .collect()
        },
    )
}
