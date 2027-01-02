//! `unserialize()` for this crate's classes: the users, tokens and
//! authentication exceptions a session stores.
//!
//! [`allow_classes`] adds the classes to an `unserialize()` class table;
//! each class is built from its `__serialize()` array (its private
//! properties for `InMemoryUser`), as its `__unserialize()` reads it.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor, Unserializer};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use crate::authentication::token::null_token::NULL_TOKEN;
use crate::authentication::token::pre_authenticated_token::PRE_AUTHENTICATED_TOKEN;
use crate::authentication::token::remember_me_token::REMEMBER_ME_TOKEN;
use crate::authentication::token::switch_user_token::SWITCH_USER_TOKEN;
use crate::authentication::token::token_interface::token_of;
use crate::authentication::token::username_password_token::USERNAME_PASSWORD_TOKEN;
use crate::authentication::token::{
    NullToken, PreAuthenticatedToken, RememberMeToken, SwitchUserToken, TokenRef,
    UsernamePasswordToken,
};
use crate::exception::Error;
use crate::exception_object::{AUTHENTICATION_EXCEPTION_CLASSES, ExceptionObject};
use crate::user::in_memory_user::IN_MEMORY_USER;
use crate::user::user_interface::user_of;
use crate::user::{InMemoryUser, UserRef};

/// The user at `__serialize()[0]` of an `AbstractToken`'s data.
pub fn parent_user(parent: &PhpArray) -> Option<UserRef> {
    parent.get(&Key::Int(0)).and_then(user_of)
}

/// The parent data at `$data[2]` of a token class with a firewall name.
fn parent_data(data: &PhpArray) -> PhpArray {
    match data.get(&Key::Int(2)) {
        Some(Value::Array(parent)) => parent.clone(),
        _ => PhpArray::new(),
    }
}

/// `new InMemoryUser(...)` from its private properties.
fn in_memory_user(data: &PhpArray) -> Result<InMemoryUser, Error> {
    let property = |name: &str| {
        data.get(&Key::from(format!("\0{IN_MEMORY_USER}\0{name}").as_str()))
            .cloned()
            .unwrap_or_default()
    };
    let text = |value: Value| match value {
        Value::String(s) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    };
    let roles = match property("roles") {
        Value::Array(roles) => roles
            .values()
            .filter_map(|role| text(role.clone()))
            .collect(),
        _ => Vec::new(),
    };
    InMemoryUser::new(
        text(property("username")).as_deref(),
        text(property("password")).as_deref(),
        roles,
        property("enabled").is_truthy(),
    )
}

fn constructor(build: fn(&PhpArray) -> Result<Object, Error>) -> TryConstructor {
    Arc::new(move |data: PhpArray| build(&data).map_err(|e| e.to_thrown()))
}

fn token_object(token: TokenRef) -> Object {
    token as Object
}

/// What adds more classes to an `unserialize()` class table.
pub type AddClasses = fn(&mut Classes);

/// The classes of other crates (a bundle's token class) that
/// [`allow_classes`] adds too.
static MORE_CLASSES: LazyLock<RwLock<Vec<AddClasses>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Lets [`allow_classes`] add the classes `add` adds (a token class of
/// another crate, as PHP's autoloader finds every class).
pub fn register_classes(add: AddClasses) {
    let mut more = MORE_CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    if !more.iter().any(|a| std::ptr::fn_addr_eq(*a, add)) {
        more.push(add);
    }
}

/// Adds the users and tokens of this crate, and those of
/// [`register_classes`], to an `unserialize()` class table.
pub fn allow_classes(classes: &mut Classes) -> &mut Classes {
    for add in MORE_CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
    {
        add(classes);
    }
    classes.allow_with_try(
        IN_MEMORY_USER,
        constructor(|data| in_memory_user(data).map(|user| Arc::new(user) as Object)),
    );
    classes.allow_with_try(
        USERNAME_PASSWORD_TOKEN,
        constructor(|data| {
            UsernamePasswordToken::unserialize(data, parent_user(&parent_data(data)))
                .map(|token| token_object(token.into_ref()))
        }),
    );
    classes.allow_with_try(
        PRE_AUTHENTICATED_TOKEN,
        constructor(|data| {
            PreAuthenticatedToken::unserialize(data, parent_user(&parent_data(data)))
                .map(|token| token_object(token.into_ref()))
        }),
    );
    classes.allow_with_try(
        REMEMBER_ME_TOKEN,
        constructor(|data| {
            RememberMeToken::unserialize(data, parent_user(&parent_data(data)))
                .map(|token| token_object(token.into_ref()))
        }),
    );
    classes.allow_with_try(
        SWITCH_USER_TOKEN,
        constructor(|data| {
            SwitchUserToken::unserialize(data).map(|token| token_object(token.into_ref()))
        }),
    );
    classes.allow_with_try(
        NULL_TOKEN,
        constructor(|_| Ok(token_object(NullToken::new_ref()))),
    );
    for short in AUTHENTICATION_EXCEPTION_CLASSES {
        let class = format!("Symfony\\Component\\Security\\Core\\Exception\\{short}");
        let name = class.clone();
        classes.allow_with_try(
            &class,
            Arc::new(move |data: PhpArray| {
                ExceptionObject::unserialize(&name, &data)
                    .map(|object| Arc::new(object) as Object)
                    .map_err(|e| e.to_thrown())
            }),
        );
    }
    classes
}

/// `unserialize($data)`: `Ok(None)` where PHP returns `false`.
///
/// The known classes are those of this crate, those of `classes` and those
/// that an application declares with
/// `php2rs_compatibility_tools::value::serialize::declare_class()`, such as
/// its users.
///
/// # Errors
///
/// What an object of the data throws.
pub fn unserialize(data: &[u8], classes: &Classes) -> Result<Option<Value>, Thrown> {
    let mut classes = classes.clone();
    allow_classes(&mut classes);
    let constants = Registry::default();
    Unserializer::new(&classes, &constants)
        .allow_all()
        .unserialize(data)
}

/// [`unserialize()`] as `ContextListener` does it for the session: with its
/// handler for unknown classes.
///
/// # Errors
///
/// What an object of the data throws, and an `ErrorException` for a class
/// that is not known.
pub fn unserialize_session(data: &[u8], classes: &Classes) -> Result<Option<Value>, Thrown> {
    let mut classes = classes.clone();
    allow_classes(&mut classes);
    let constants = Registry::default();
    Unserializer::new(&classes, &constants)
        .allow_all()
        .callback(
            "Symfony\\Component\\Security\\Http\\Firewall\\ContextListener::handleUnserializeCallback",
            &|class| {
                Err(Thrown::new(
                    "ErrorException",
                    format!("Class not found: {class}"),
                    CLASS_NOT_FOUND,
                ))
            },
        )
        .unserialize(data)
}

/// The code of `ContextListener` for what it catches.
const CLASS_NOT_FOUND: i64 = 0x0373_13bc;

/// The token a value unserialized to.
pub fn unserialized_token(value: &Value) -> Option<TokenRef> {
    token_of(value)
}
