//! Port of `EntityUserProvider`: provides the users of a Doctrine entity.
//!
//! The users are PHP objects ([`EntityUser`]); a provider registers them,
//! so that the token of a session gets its user back. `instanceof` on the
//! repository is the ORM repository's class
//! ([`EntityRepository::instance_of`]), and its `loadUserByIdentifier()`,
//! `refreshUser()` and `upgradePassword()` are the methods registered for
//! that class (`EntityRepository::call`). The repository of another
//! object manager implements none of these interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Security/User/EntityUserProvider.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::mapping::ClassMetadata;
use php2rust_doctrine_persistence::{
    ManagerRegistry, ObjectManager, ObjectRepository, php_reflection,
};
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_core::user::user_provider_interface::{
    AttributesBasedUserProviderInterface, UserProviderInterface,
};

use super::entity_user::EntityUser;
use super::user_loader_interface::USER_LOADER_INTERFACE;
use crate::form::values::OBJECT_REPOSITORY;

/// `EntityUserProvider::class`.
pub const ENTITY_USER_PROVIDER: &str =
    "Symfony\\Bridge\\Doctrine\\Security\\User\\EntityUserProvider";

/// `Symfony\Component\Security\Core\User\UserProviderInterface`.
const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";

/// `Symfony\Component\Security\Core\User\PasswordUpgraderInterface`.
const PASSWORD_UPGRADER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordUpgraderInterface";

/// The repository of the entity: the ORM's, or another manager's.
enum Repository {
    Orm(Arc<EntityRepository>),
    Other(Arc<dyn ObjectRepository>),
}

impl Repository {
    /// `$repository instanceof $interface`.
    fn implements(&self, interface: &str) -> bool {
        match self {
            Self::Orm(repository) => repository.instance_of(interface),
            Self::Other(_) => false,
        }
    }

    /// `$repository->$method(...$arguments)`, on a repository that
    /// implements the interface of the method.
    fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, Error> {
        match self {
            Self::Orm(repository) => {
                run_now(repository.call(method, arguments)).map_err(Error::thrown)
            }
            Self::Other(_) => Err(Error::php(
                "BadMethodCallException",
                format!("Call to undefined method {OBJECT_REPOSITORY}::{method}()"),
            )),
        }
    }

    /// `get_debug_type($repository)`.
    fn debug_type(&self) -> &str {
        match self {
            Self::Orm(repository) => repository.get_repository_class(),
            Self::Other(_) => OBJECT_REPOSITORY,
        }
    }

    fn find_one_by(&self, criteria: &PhpArray) -> Result<Option<Object>, Thrown> {
        match self {
            Self::Orm(repository) => ObjectRepository::find_one_by(repository.as_ref(), criteria),
            Self::Other(repository) => repository.find_one_by(criteria),
        }
    }

    fn find(&self, id: &Value) -> Result<Option<Object>, Thrown> {
        match self {
            Self::Orm(repository) => ObjectRepository::find(repository.as_ref(), id),
            Self::Other(repository) => repository.find(id),
        }
    }
}

/// `new UserNotFoundException($message)` with `setUserIdentifier()`.
fn user_not_found(message: String, identifier: String) -> Error {
    Error::new(Class::UserNotFound(Some(identifier)), message)
}

/// `get_debug_type($user)`.
fn debug_type(user: &UserRef) -> String {
    user.class().to_owned()
}

/// `EntityUserProvider`.
pub struct EntityUserProvider {
    registry: Arc<dyn ManagerRegistry>,
    class_or_alias: String,
    property: Option<String>,
    manager_name: Option<String>,
    class: OnceLock<String>,
}

impl fmt::Debug for EntityUserProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntityUserProvider")
            .field("class_or_alias", &self.class_or_alias)
            .field("property", &self.property)
            .field("manager_name", &self.manager_name)
            .finish_non_exhaustive()
    }
}

impl EntityUserProvider {
    /// `new EntityUserProvider($registry, $classOrAlias, $property,
    /// $managerName)`.
    #[must_use]
    pub fn new(
        registry: Arc<dyn ManagerRegistry>,
        class_or_alias: &str,
        property: Option<&str>,
        manager_name: Option<&str>,
    ) -> Self {
        EntityUser::register();
        Self {
            registry,
            class_or_alias: class_or_alias.to_owned(),
            property: property.map(str::to_owned),
            manager_name: manager_name.map(str::to_owned),
            class: OnceLock::new(),
        }
    }

    /// `loadUserByIdentifier($identifier, $attributes)`.
    ///
    /// # Errors
    ///
    /// A `UserNotFoundException` when no user has this identifier, an
    /// `\InvalidArgumentException` when the repository is not a
    /// `UserLoaderInterface` and no property is set, or what Doctrine
    /// throws.
    pub fn load_user(
        &self,
        identifier: &str,
        attributes: Option<&PhpArray>,
    ) -> Result<UserRef, Error> {
        let repository = self.get_repository()?;
        let user = if let Some(property) = &self.property {
            let mut criteria = PhpArray::new();
            criteria.insert(property.as_str(), Value::string(identifier));
            repository
                .find_one_by(&criteria)
                .map_err(Error::thrown)?
                .map_or(Value::Null, Value::Object)
        } else {
            if !repository.implements(USER_LOADER_INTERFACE) {
                return Err(Error::php(
                    "InvalidArgumentException",
                    format!(
                        "You must either make the \"{}\" entity Doctrine Repository (\"{}\") implement \"Symfony\\Bridge\\Doctrine\\Security\\User\\UserLoaderInterface\" or set the \"property\" option in the corresponding entity provider configuration.",
                        self.class_or_alias,
                        repository.debug_type()
                    ),
                ));
            }

            let mut arguments = vec![Value::string(identifier)];
            if let Some(attributes) = attributes {
                arguments.push(Value::Array(attributes.clone()));
            }
            repository.call("loadUserByIdentifier", arguments)?
        };

        match user {
            Value::Object(user) => Ok(EntityUser::user(user)),
            _ => Err(user_not_found(
                format!("User \"{identifier}\" not found."),
                identifier.to_owned(),
            )),
        }
    }

    fn get_object_manager(&self) -> Result<Arc<dyn ObjectManager>, Error> {
        self.registry
            .get_manager(self.manager_name.as_deref())
            .map_err(Error::thrown)
    }

    fn get_repository(&self) -> Result<Repository, Error> {
        let manager = self.get_object_manager()?;
        if let Some(entity_manager) = entity_manager_of(Arc::clone(&manager)) {
            return entity_manager
                .get_repository(&self.class_or_alias)
                .map(Repository::Orm)
                .map_err(Error::thrown);
        }
        manager
            .get_repository(&self.class_or_alias)
            .map(Repository::Other)
            .map_err(Error::thrown)
    }

    fn get_class(&self) -> Result<String, Error> {
        if let Some(class) = self.class.get() {
            return Ok(class.clone());
        }

        let mut class = self.class_or_alias.clone();
        if class.contains(':') {
            class = self.get_class_metadata()?.get_name();
        }

        Ok(self.class.get_or_init(|| class).clone())
    }

    fn get_class_metadata(&self) -> Result<Arc<dyn ClassMetadata>, Error> {
        self.get_object_manager()?
            .get_class_metadata(&self.class_or_alias)
            .map_err(Error::thrown)
    }

    /// `if (!$user instanceof $class)`: an `UnsupportedUserException`.
    fn check_class(&self, user: &UserRef) -> Result<(), Error> {
        let class = self.get_class()?;
        if user.instance_of(&class) {
            Ok(())
        } else {
            Err(Error::new(
                Class::UnsupportedUser,
                format!("Instances of \"{}\" are not supported.", debug_type(user)),
            ))
        }
    }
}

impl UserProviderInterface for EntityUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.check_class(user)?;

        let repository = self.get_repository()?;
        let object = EntityUser::object(user);
        let refreshed = if repository.implements(USER_PROVIDER_INTERFACE) {
            match repository.call("refreshUser", vec![Value::Object(object)])? {
                Value::Object(refreshed) => refreshed,
                other => {
                    return Err(Error::php(
                        "TypeError",
                        format!(
                            "{}::refreshUser(): Return value must be of type Symfony\\Component\\Security\\Core\\User\\UserInterface, {} returned",
                            repository.debug_type(),
                            other.debug_type()
                        ),
                    ));
                }
            }
        } else {
            // The user must be reloaded via the primary key as all other data
            // might have changed without proper persistence in the database.
            // That's the case when the user has been changed by a form with
            // validation errors.
            let id = self
                .get_class_metadata()?
                .get_identifier_values(&object)
                .map_err(Error::thrown)?;
            if id.is_empty() {
                return Err(Error::php(
                    "InvalidArgumentException",
                    "You cannot refresh a user from the EntityUserProvider that does not contain an identifier. The user object has to be serialized with its own identifier mapped by Doctrine.",
                ));
            }

            let id = Value::Array(id);
            let Some(refreshed) = repository.find(&id).map_err(Error::thrown)? else {
                let json = symfony_config::php::json_encode(&id)
                    .map_or_default(|json| String::from_utf8_lossy(&json).into_owned());
                return Err(user_not_found(
                    format!("User with id {json} not found."),
                    json,
                ));
            };
            refreshed
        };

        let manager = self.get_object_manager()?;
        let refreshed_value = Value::Object(Object::clone(&refreshed));
        if manager.is_uninitialized_object(&refreshed_value) {
            manager
                .initialize_object(&refreshed)
                .map_err(Error::thrown)?;
        }

        Ok(EntityUser::user(refreshed))
    }

    fn supports_class(&self, class: &str) -> bool {
        self.get_class().is_ok_and(|own| {
            class.eq_ignore_ascii_case(&own)
                || (!class.eq_ignore_ascii_case(&own) && php_reflection::is_a(class, &own))
        })
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.load_user(identifier, None)
    }

    fn class(&self) -> &'static str {
        ENTITY_USER_PROVIDER
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        Some(self)
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        Some(self)
    }
}

impl AttributesBasedUserProviderInterface for EntityUserProvider {
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        self.load_user(identifier, Some(attributes))
    }
}

impl PasswordUpgraderInterface for EntityUserProvider {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        self.check_class(user)?;

        let repository = self.get_repository()?;
        if repository.implements(PASSWORD_UPGRADER_INTERFACE) {
            repository.call(
                "upgradePassword",
                vec![
                    Value::Object(EntityUser::object(user)),
                    Value::string(new_hashed_password),
                ],
            )?;
        }

        Ok(())
    }
}
