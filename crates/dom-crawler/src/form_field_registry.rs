//! Port of Symfony\Component\DomCrawler\FormFieldRegistry.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler FormFieldRegistry.php
//!
//! Upstream's nested PHP array of fields is [`Entry`]: a field, or a
//! [`Group`] of entries with PHP array keys (`name[]` appends at the next
//! integer key, `"0"` is the key `0`).

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::error::Error;
use crate::field::FormField;

/// A field, or the fields under a name (`FormField|array`).
#[derive(Debug, Clone)]
pub enum Entry {
    Field(FormField),
    Group(Group),
}

impl Entry {
    /// The field, if this is one.
    #[must_use]
    pub const fn as_field(&self) -> Option<&FormField> {
        match self {
            Self::Field(f) => Some(f),
            Self::Group(_) => None,
        }
    }

    /// The field, if this is one, mutable.
    pub const fn as_field_mut(&mut self) -> Option<&mut FormField> {
        match self {
            Self::Field(f) => Some(f),
            Self::Group(_) => None,
        }
    }

    /// The group, if this is one.
    #[must_use]
    pub const fn as_group(&self) -> Option<&Group> {
        match self {
            Self::Group(g) => Some(g),
            Self::Field(_) => None,
        }
    }
}

/// The entries under a name, in insertion order.
#[derive(Debug, Clone, Default)]
pub struct Group {
    entries: Vec<(Key, Entry)>,
    next: i64,
}

impl Group {
    /// `count()`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it has no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries, with their keys.
    pub fn iter(&self) -> impl Iterator<Item = (&Key, &Entry)> {
        self.entries.iter().map(|(k, e)| (k, e))
    }

    /// The entry at a key.
    #[must_use]
    pub fn get(&self, key: &Key) -> Option<&Entry> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, e)| e)
    }

    fn get_mut(&mut self, key: &Key) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, e)| e)
    }

    /// `&$target[$path]`: the entry, created (as an empty group) when
    /// missing; `''` appends.
    fn slot(&mut self, path: &str) -> &mut Entry {
        let key = if path.is_empty() {
            Key::Int(self.next)
        } else {
            Key::from_bytes(path.as_bytes())
        };
        if let Key::Int(i) = key
            && i >= self.next
        {
            self.next = i.saturating_add(1);
        }
        let at = if let Some(at) = self.entries.iter().position(|(k, _)| *k == key) {
            at
        } else {
            self.entries.push((key, Entry::Group(Self::default())));
            self.entries.len() - 1
        };
        &mut self.entries[at].1
    }

    fn remove(&mut self, key: &Key) {
        self.entries.retain(|(k, _)| k != key);
    }
}

/// `FormFieldRegistry`: the fields of a form, by name.
#[derive(Debug, Clone, Default)]
pub struct FormFieldRegistry {
    fields: Group,
}

impl FormFieldRegistry {
    /// `add()`: adds a field at the path of its name.
    pub fn add(&mut self, field: FormField) {
        let segments = get_segments(field.get_name());
        let mut target = &mut self.fields;
        let Some((last, init)) = segments.split_last() else {
            return;
        };
        for path in init {
            let slot = target.slot(path);
            if !matches!(slot, Entry::Group(_)) {
                *slot = Entry::Group(Group::default());
            }
            let Entry::Group(group) = slot else {
                return;
            };
            target = group;
        }
        *target.slot(last) = Entry::Field(field);
    }

    /// `remove()`: removes the field (or fields) at the name.
    pub fn remove(&mut self, name: &str) {
        let segments = get_segments(name);
        let mut target = &mut self.fields;
        let Some((last, init)) = segments.split_last() else {
            return;
        };
        for path in init {
            match target.get_mut(&Key::from_bytes(path.as_bytes())) {
                Some(Entry::Group(group)) => target = group,
                _ => return,
            }
        }
        target.remove(&Key::from_bytes(last.as_bytes()));
    }

    /// `get()`: the field, or fields, at the name.
    ///
    /// # Errors
    ///
    /// "Unreachable field" when there is none.
    pub fn get(&self, name: &str) -> Result<&Entry, Error> {
        let segments = get_segments(name);
        let mut entry: Option<&Entry> = None;
        let mut target = &self.fields;
        for path in &segments {
            let found = target.get(&Key::from_bytes(path.as_bytes()));
            let found =
                found.ok_or_else(|| Error::invalid(format!("Unreachable field \"{path}\".")))?;
            entry = Some(found);
            if let Entry::Group(group) = found {
                target = group;
            } else {
                target = EMPTY.get_or_init(Group::default);
            }
        }
        entry.ok_or_else(|| Error::invalid("Unreachable field \"\"."))
    }

    /// [`Self::get`], mutable.
    ///
    /// # Errors
    ///
    /// As [`Self::get`].
    pub fn get_mut(&mut self, name: &str) -> Result<&mut Entry, Error> {
        let segments = get_segments(name);
        let unreachable = |path: &str| Error::invalid(format!("Unreachable field \"{path}\"."));
        let mut target = &mut self.fields;
        for (i, path) in segments.iter().enumerate() {
            let entry = target
                .get_mut(&Key::from_bytes(path.as_bytes()))
                .ok_or_else(|| unreachable(path))?;
            let Some(next) = segments.get(i + 1) else {
                return Ok(entry);
            };
            match entry {
                Entry::Group(group) => target = group,
                Entry::Field(_) => return Err(unreachable(next)),
            }
        }
        Err(unreachable(""))
    }

    /// `has()`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_ok()
    }

    /// `set()`: the value of the field at the name; an array sets the
    /// fields under it.
    ///
    /// # Errors
    ///
    /// No field at a name, a compound field given a scalar, or a value
    /// the field does not take.
    pub fn set(&mut self, name: &str, value: &Value) -> Result<(), Error> {
        let target = self.get_mut(name)?;
        let is_array = matches!(value, Value::Array(_));
        match target {
            Entry::Field(field) if !is_array || field.as_choice().is_some() => {
                field.set_value(value)
            }
            _ => match value {
                Value::Array(values) => {
                    let mut flat = Vec::new();
                    walk_values(values, name, &mut flat);
                    for (k, v) in flat {
                        self.set(&k, &v)?;
                    }
                    Ok(())
                }
                _ => Err(Error::invalid(format!(
                    "Cannot set value on a compound field \"{name}\"."
                ))),
            },
        }
    }

    /// `all()`: the fields by their full name (`base[key]...`).
    #[must_use]
    pub fn all(&self) -> Vec<(String, &FormField)> {
        let mut output: Vec<(String, &FormField)> = Vec::new();
        walk(&self.fields, "", &mut output);
        output
    }

    /// `all()`, mutable.
    pub fn all_mut(&mut self) -> Vec<(String, &mut FormField)> {
        let mut output = Vec::new();
        walk_mut(&mut self.fields, "", &mut output);
        output
    }
}

static EMPTY: std::sync::OnceLock<Group> = std::sync::OnceLock::new();

/// The path of a key under a base: `base[key]`, or the key when the base
/// is empty.
fn path(base: &str, key: &Key) -> String {
    let key = String::from_utf8_lossy(&key.bytes()).into_owned();
    if base.is_empty() {
        key
    } else {
        format!("{base}[{key}]")
    }
}

fn walk<'a>(group: &'a Group, base: &str, output: &mut Vec<(String, &'a FormField)>) {
    for (k, v) in &group.entries {
        let p = path(base, k);
        match v {
            Entry::Group(g) => walk(g, &p, output),
            Entry::Field(f) => match output.iter_mut().find(|(n, _)| *n == p) {
                Some(existing) => existing.1 = f,
                None => output.push((p, f)),
            },
        }
    }
}

fn walk_mut<'a>(group: &'a mut Group, base: &str, output: &mut Vec<(String, &'a mut FormField)>) {
    for (k, v) in &mut group.entries {
        let p = path(base, k);
        match v {
            Entry::Group(g) => walk_mut(g, &p, output),
            Entry::Field(f) => {
                output.retain(|(n, _)| *n != p);
                output.push((p, f));
            }
        }
    }
}

/// `walk()` over a value array.
fn walk_values(array: &PhpArray, base: &str, output: &mut Vec<(String, Value)>) {
    for (k, v) in array.iter() {
        let p = path(base, k);
        match v {
            Value::Array(a) => walk_values(a, &p, output),
            v => match output.iter_mut().find(|(n, _)| *n == p) {
                Some(existing) => existing.1 = v.clone(),
                None => output.push((p, v.clone())),
            },
        }
    }
}

/// `getSegments()`: `a[b][c]` is `a`, `b`, `c`.
fn get_segments(name: &str) -> Vec<String> {
    // /^(?P<base>[^[]+)(?P<extra>(\[.*)|$)/: a base, then `[` or the end.
    // `.` stops at a line break: the extra part ends at one (and the
    // match fails when a line break stays before the end).
    let Some(base_len) = name.find('[').or(Some(name.len())).filter(|&l| l > 0) else {
        return vec![name.to_owned()];
    };
    let base = &name[..base_len];
    let mut extra = &name[base_len..];
    if let Some(nl) = extra.find('\n') {
        if extra[nl..] != *"\n" {
            return vec![name.to_owned()];
        }
        extra = &extra[..nl];
    }
    let mut segments = vec![base.to_owned()];
    while !extra.is_empty() && extra != "0" {
        // /^\[(?P<segment>.*?)\](?P<extra>.*)$/
        if let Some(rest) = extra.strip_prefix('[')
            && let Some(close) = rest.find(']')
        {
            segments.push(rest[..close].to_owned());
            extra = &rest[close + 1..];
        } else {
            segments.push(extra.to_owned());
            break;
        }
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::get_segments;

    #[test]
    fn segments() {
        assert_eq!(get_segments("a[b][]"), ["a", "b", ""]);
        assert_eq!(get_segments("a"), ["a"]);
    }
}
