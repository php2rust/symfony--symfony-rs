//! Port of Symfony\Bundle\FrameworkBundle\Secrets\DotenvVault.php: the
//! local vault, plain values in a dotenv file (`.env.<env>.local`), read
//! back from `$_ENV` and `$_SERVER` once the file is loaded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Secrets/DotenvVault.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_dotenv::Globals;

use super::{ABSTRACT_VAULT, AbstractVault, get_pretty_path, validate_name};

/// `class DotenvVault extends AbstractVault`. The globals are those of
/// the process (`$_ENV`, `$_SERVER`).
pub struct DotenvVault {
    dotenv_file: String,
    globals: Arc<Mutex<Globals>>,
    last_message: Mutex<Option<String>>,
}

impl std::fmt::Debug for DotenvVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DotenvVault")
            .field("dotenv_file", &self.dotenv_file)
            .finish_non_exhaustive()
    }
}

/// Where `/^$name=((\\'|'[^']++')++|.*)/m` matches the value after
/// `name=` at `start`: its end.
fn value_end(content: &[u8], start: usize) -> usize {
    let mut end = start;
    loop {
        let rest = &content[end..];
        if rest.starts_with(b"\\'") {
            end += 2;
        } else if rest.first() == Some(&b'\'')
            && let Some(close) = rest[1..].iter().position(|&b| b == b'\'')
            && close > 0
        {
            end += close + 2;
        } else {
            break;
        }
    }
    if end > start {
        return end;
    }
    // `.*`: up to the end of the line
    start
        + content[start..]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(content.len() - start)
}

/// `preg_replace("/^$name=((\\\\'|'[^']++')++|.*)(\n?)/m", ...)`: each
/// line that sets `name` (with its value, and its line feed when
/// `with_line_feed`) replaced by `replacement`; the count of matches.
fn replace_assignments(
    content: &[u8],
    name: &str,
    replacement: &[u8],
    with_line_feed: bool,
) -> (Vec<u8>, usize) {
    let prefix = format!("{name}=");
    let mut out = Vec::with_capacity(content.len());
    let mut count = 0;
    let mut copied = 0;
    let mut position = 0;
    while position <= content.len() {
        let at_line_start = position == 0 || content[position - 1] == b'\n';
        if at_line_start && content[position..].starts_with(prefix.as_bytes()) {
            let mut end = value_end(content, position + prefix.len());
            if with_line_feed && content.get(end) == Some(&b'\n') {
                end += 1;
            }
            out.extend_from_slice(&content[copied..position]);
            out.extend_from_slice(replacement);
            copied = end;
            count += 1;
            position = end;
            continue;
        }
        match content[position..].iter().position(|&b| b == b'\n') {
            Some(i) => position += i + 1,
            None => break,
        }
    }
    out.extend_from_slice(&content[copied..]);
    (out, count)
}

/// `'' !== ($v ?? '')`.
fn is_set(value: &Value) -> bool {
    !matches!(value, Value::Null) && !matches!(value, Value::String(s) if s.as_bytes().is_empty())
}

/// `preg_match('/^\w+$/D', $k)`.
fn is_word(key: &Key) -> bool {
    let bytes = key.bytes();
    !bytes.is_empty()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

impl DotenvVault {
    /// `DotenvVault::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\DotenvVault";

    /// `new DotenvVault($dotenvFile)`, over the process's globals.
    pub fn new(dotenv_file: &str, globals: Arc<Mutex<Globals>>) -> Self {
        Self {
            dotenv_file: dotenv_file.replace('/', std::path::MAIN_SEPARATOR_STR),
            globals,
            last_message: Mutex::new(None),
        }
    }

    fn globals(&self) -> std::sync::MutexGuard<'_, Globals> {
        self.globals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `is_file($this->dotenvFile) ? file_get_contents($this->dotenvFile)
    /// : ''`.
    fn content(&self) -> Result<Vec<u8>, Thrown> {
        let path = to_path(self.dotenv_file.as_bytes()).unwrap_or_default();
        if !path.is_file() {
            return Ok(Vec::new());
        }
        std::fs::read(&path).map_err(|e| {
            Thrown::new(
                "ErrorException",
                format!(
                    "file_get_contents({}): Failed to open stream: {e}",
                    self.dotenv_file
                ),
                0,
            )
        })
    }

    /// `file_put_contents($this->dotenvFile, $content)`.
    fn write(&self, content: &[u8]) -> Result<(), Thrown> {
        std::fs::write(
            to_path(self.dotenv_file.as_bytes()).unwrap_or_default(),
            content,
        )
        .map_err(|e| {
            Thrown::new(
                "ErrorException",
                format!(
                    "file_put_contents({}): Failed to open stream: {e}",
                    self.dotenv_file
                ),
                0,
            )
        })
    }
}

impl AbstractVault for DotenvVault {
    fn get_last_message(&self) -> Option<String> {
        self.last_message
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_last_message(&self, message: Option<String>) {
        *self
            .last_message
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = message;
    }

    fn generate_keys(&self, _override_keys: bool) -> Result<bool, Thrown> {
        self.set_last_message(Some(
            "The dotenv vault doesn't encrypt secrets thus doesn't need keys.".to_owned(),
        ));

        Ok(false)
    }

    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown> {
        self.set_last_message(None);
        validate_name(name)?;
        let mut v = Vec::with_capacity(value.len());
        for &b in value {
            if b == b'\'' {
                v.extend_from_slice(b"'\\''");
            } else {
                v.push(b);
            }
        }
        let mut assignment = format!("{name}='").into_bytes();
        assignment.extend_from_slice(&v);
        assignment.push(b'\'');

        let content = self.content()?;
        let (mut content, count) = replace_assignments(&content, name, &assignment, false);

        if count == 0 {
            content.extend_from_slice(&assignment);
            content.push(b'\n');
        }

        self.write(&content)?;

        self.set_last_message(Some(format!(
            "Secret \"{name}\" {} in \"{}\".",
            if count > 0 { "updated" } else { "added" },
            get_pretty_path(&self.dotenv_file)
        )));
        Ok(())
    }

    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown> {
        self.set_last_message(None);
        validate_name(name)?;
        let key = Key::from_bytes(name.as_bytes());
        let v = {
            let globals = self.globals();
            match globals.env.get(&key) {
                Some(value) if !value.is_null() => value.clone(),
                _ if name.starts_with("HTTP_") => Value::Null,
                _ => globals.server.get(&key).cloned().unwrap_or(Value::Null),
            }
        };

        if !is_set(&v) {
            self.set_last_message(Some(format!(
                "Secret \"{name}\" not found in \"{}\".",
                get_pretty_path(&self.dotenv_file)
            )));
            return Ok(None);
        }

        Ok(Some(php2rs_compatibility_tools::value::ops::to_string(&v)?))
    }

    fn remove(&self, name: &str) -> Result<bool, Thrown> {
        self.set_last_message(None);
        validate_name(name)?;

        let content = self.content()?;
        let (content, count) = replace_assignments(&content, name, b"", true);

        if count > 0 {
            self.write(&content)?;
            self.set_last_message(Some(format!(
                "Secret \"{name}\" removed from file \"{}\".",
                get_pretty_path(&self.dotenv_file)
            )));
            return Ok(true);
        }

        self.set_last_message(Some(format!(
            "Secret \"{name}\" not found in \"{}\".",
            get_pretty_path(&self.dotenv_file)
        )));
        Ok(false)
    }

    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown> {
        self.set_last_message(None);
        let mut secrets = PhpArray::new();

        let globals = self.globals();
        for variables in [&globals.env, &globals.server] {
            for (k, v) in variables.iter() {
                if is_set(v) && is_word(k) {
                    let value = match v {
                        Value::String(_) if reveal => v.clone(),
                        _ => Value::Null,
                    };
                    secrets.insert(k.clone(), value);
                }
            }
        }

        Ok(secrets)
    }
}

impl PhpObject for DotenvVault {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [Self::CLASS, ABSTRACT_VAULT]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        super::VAULT_METHODS
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        super::call_vault_method(self, name, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::replace_assignments;

    #[test]
    fn replaces_single_quoted_values_across_lines() {
        let (out, count) = replace_assignments(b"A=1\nfoo='a\nb'\nB=2\n", "foo", b"foo='x'", false);
        assert_eq!((out.as_slice(), count), (&b"A=1\nfoo='x'\nB=2\n"[..], 1));
    }

    #[test]
    fn removes_the_line_and_its_line_feed() {
        let (out, count) = replace_assignments(b"foo=bar\nB=2\n", "foo", b"", true);
        assert_eq!((out.as_slice(), count), (&b"B=2\n"[..], 1));
    }

    #[test]
    fn leaves_other_names_alone() {
        let (out, count) = replace_assignments(b"foobar=1\n", "foo", b"", true);
        assert_eq!((out.as_slice(), count), (&b"foobar=1\n"[..], 0));
    }
}
