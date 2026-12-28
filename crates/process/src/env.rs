//! What Process reads from PHP's environment: `getenv()`, `putenv()`,
//! `$_ENV` and `$_SERVER`, for the current thread.
//!
//! PHP reads and changes the process environment. Changing it is `unsafe`
//! in Rust (other threads may read it), so `putenv()` and `$_ENV[...] =`
//! write an overlay that the readers here apply over the process
//! environment, as the Console and Dotenv crates do. The overlay is per
//! thread: tests that set variables do not see each other's. A child
//! process gets the variables Process passes it, overlay included.
//!
//! PHP's CLI without a php.ini fills `$_ENV` and `$_SERVER` from the
//! process environment (`variables_order` "EGPCS").
//!
//! Upstream: none

use std::cell::RefCell;

use php2rs_compatibility_tools::value::path::from_os_string;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

#[derive(Default)]
struct Overlay {
    /// `putenv('NAME=value')` is `Some(value)`, `putenv('NAME')` is `None`.
    env: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    /// `$_ENV[$name] = $value` is `Some(value)`, `unset()` is `None`.
    superglobal_env: Vec<(Key, Option<Value>)>,
    /// `$_SERVER[$name] = $value` is `Some(value)`, `unset()` is `None`.
    server: Vec<(Key, Option<Value>)>,
}

thread_local! {
    static OVERLAY: RefCell<Overlay> = RefCell::new(Overlay::default());
}

fn process_environment() -> Vec<(Vec<u8>, Vec<u8>)> {
    std::env::vars_os()
        .map(|(k, v)| (from_os_string(k), from_os_string(v)))
        .collect()
}

/// Whether two variable names are the same: case ignored on Windows,
/// as the Windows environment does.
fn same_name(a: &[u8], b: &[u8]) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// `getenv($name)`: `None` is PHP's `false`.
pub fn getenv(name: &str) -> Option<Vec<u8>> {
    let overlay = OVERLAY.with(|o| {
        o.borrow()
            .env
            .iter()
            .rev()
            .find(|(k, _)| same_name(k, name.as_bytes()))
            .map(|(_, v)| v.clone())
    });
    match overlay {
        Some(value) => value,
        None => std::env::var_os(name).map(from_os_string),
    }
}

/// `getenv()` with no argument: every variable, in the process
/// environment's order, then the ones `putenv()` added.
pub fn getenv_all() -> PhpArray {
    let mut all: Vec<(Vec<u8>, Vec<u8>)> = process_environment();
    OVERLAY.with(|o| {
        for (name, value) in &o.borrow().env {
            let position = all.iter().position(|(k, _)| same_name(k, name));
            match (position, value) {
                (Some(i), Some(v)) => all[i].1.clone_from(v),
                (Some(i), None) => {
                    all.remove(i);
                }
                (None, Some(v)) => all.push((name.clone(), v.clone())),
                (None, None) => {}
            }
        }
    });
    let mut array = PhpArray::new();
    for (name, value) in all {
        array.insert(
            Key::from(php2rs_compatibility_tools::value::PhpString::from(name)),
            Value::string(value),
        );
    }
    array
}

/// `getenv()` as the variables a child process gets.
pub fn getenv_all_os() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    getenv_all()
        .iter()
        .filter_map(|(k, v)| {
            let name =
                php2rs_compatibility_tools::value::path::to_os_str(&key_bytes(k))?.to_os_string();
            let value =
                php2rs_compatibility_tools::value::path::to_os_str(v.to_php_string()?.as_bytes())?
                    .to_os_string();
            Some((name, value))
        })
        .collect()
}

/// An array key as PHP's string conversion writes it.
pub(crate) fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `putenv("$name=$value")`, or `putenv($name)` with `None` to unset.
pub fn putenv(name: &str, value: Option<&str>) {
    OVERLAY.with(|o| {
        o.borrow_mut().env.push((
            name.as_bytes().to_vec(),
            value.map(|v| v.as_bytes().to_vec()),
        ));
    });
}

fn superglobal(changes: &[(Key, Option<Value>)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in process_environment() {
        array.insert(
            Key::from(php2rs_compatibility_tools::value::PhpString::from(name)),
            Value::string(value),
        );
    }
    for (key, value) in changes {
        match value {
            Some(v) => array.insert(key.clone(), v.clone()),
            None => {
                array.remove(key);
            }
        }
    }
    array
}

/// `$_ENV`.
pub fn env_superglobal() -> PhpArray {
    OVERLAY.with(|o| superglobal(&o.borrow().superglobal_env))
}

/// `$_ENV[$name] = $value`, or `unset($_ENV[$name])` with `None`.
pub fn set_env(name: &str, value: Option<Value>) {
    OVERLAY.with(|o| {
        o.borrow_mut()
            .superglobal_env
            .push((Key::from(name), value));
    });
}

/// `$_SERVER`.
pub fn server_superglobal() -> PhpArray {
    OVERLAY.with(|o| superglobal(&o.borrow().server))
}

/// `$_SERVER[$name] = $value`, or `unset($_SERVER[$name])` with `None`.
pub fn set_server(name: &str, value: Option<Value>) {
    OVERLAY.with(|o| o.borrow_mut().server.push((Key::from(name), value)));
}
