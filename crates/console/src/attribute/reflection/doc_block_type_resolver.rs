//! Port of Symfony\Component\Console\Attribute\Reflection\DocBlockTypeResolver.php:
//! the item class of an `array` parameter or property from its `PHPDoc`.
//!
//! Reads tags like `@param list<Foo> $items`, `@param Foo[] $items` or
//! `@var array<int, Foo>` and resolves the item name against the declaring
//! file's namespace and `use` statements. PHP reads both from the file.
//! Here the member's declaration holds the doc comment
//! ([`Parameter::documented`]) and the file's imports
//! ([`Parameter::in_file`]); without them, a name stays as it is written,
//! as PHP leaves it for code without a file.
//!
//! [`Parameter::documented`]: super::reflection_member::Parameter::documented
//! [`Parameter::in_file`]: super::reflection_member::Parameter::in_file
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Reflection/DocBlockTypeResolver.php

use std::sync::LazyLock;

use fancy_regex::{Captures, Regex};

use super::reflection_member::ReflectionMember;

/// A `PHPDoc` type expression: a name (optionally nullable, qualified or
/// prefixed like `non-empty-`) with optional generics and array suffixes,
/// e.g. `Foo[]`, `?list<Foo>`, `array<int, Foo>`, `non-empty-list<Foo>`,
/// `Foo[]|null`.
const TYPE_PATTERN: &str = r"(?:null\s*\|\s*)?\??[\w\\-]+(?:<[^>]*>)?(?:\[\])*(?:\s*\|\s*null)?";

type Pattern = LazyLock<Option<Regex>>;

static PARAM_TAG: Pattern = LazyLock::new(|| {
    let tag = format!(r"@param\s+({TYPE_PATTERN})\s+(?:&\s*)?(?:\.\.\.)?\$(\w+)");
    Regex::new(&tag).ok()
});
static VAR_TAG: Pattern =
    LazyLock::new(|| Regex::new(&format!(r"@var\s+({TYPE_PATTERN})(?=\s|\*/)")).ok());
static NULLABILITY: Pattern =
    LazyLock::new(|| Regex::new(r"(?i)^\?|^null\s*\||\s*\|\s*null$").ok());
static ARRAY_SUFFIX: Pattern = LazyLock::new(|| Regex::new(r"^([\w\\]+)\[\]$").ok());
static GENERIC: Pattern = LazyLock::new(|| {
    Regex::new(
        r"^(?:non-empty-)?(?:list|array)<\s*(?:[^,>]+,\s*)?(?:\?|null\s*\|\s*)?([\w\\]+)(?:\s*\|\s*null)?>$",
    )
    .ok()
});

/// The namespace of a file and its `use` statements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileContext {
    /// The namespace, `""` for the global one.
    pub namespace: String,
    /// The imported classes, by their alias in lower case.
    uses: Vec<(String, String)>,
}

impl FileContext {
    /// A file of `namespace` with these class imports, each the text of a
    /// `use` statement (`A\B`, `A\B as C`, `A\{B, C as D}`).
    pub fn new(namespace: &str, statements: &[&str]) -> Self {
        let mut this = Self {
            namespace: namespace.trim_start_matches('\\').to_owned(),
            uses: Vec::new(),
        };
        for statement in statements {
            this.collect_uses(statement);
        }
        this
    }

    /// `collectUses($statement, $uses)`.
    fn collect_uses(&mut self, statement: &str) {
        // Grouped imports: "A\B\{C, D as E}".
        let grouped = statement
            .strip_suffix('}')
            .and_then(|statement| statement.split_once("\\{"))
            .filter(|(prefix, _)| !prefix.is_empty());
        let Some((prefix, parts)) = grouped else {
            self.add_use(statement);
            return;
        };
        for part in parts.split(',') {
            self.add_use(&format!("{}\\{}", prefix.trim(), part.trim()));
        }
    }

    /// `addUse($import, $uses)`.
    fn add_use(&mut self, import: &str) {
        let import = import.trim().trim_start_matches('\\');
        if import.is_empty() {
            return;
        }

        let words: Vec<&str> = import.split_whitespace().collect();
        let (class, alias) = match words.as_slice() {
            [class, r#as, alias] if r#as.eq_ignore_ascii_case("as") => (*class, *alias),
            _ => (import, import.rsplit('\\').next().unwrap_or_default()),
        };
        let alias = alias.to_lowercase();
        self.uses.retain(|(a, _)| *a != alias);
        self.uses.push((alias, class.to_owned()));
    }
}

/// `resolveArrayItemClass($member)`: the fully-qualified item class of an
/// `array` member, or `None` when the member has no `PHPDoc` or its item
/// type is not a class.
pub fn resolve_array_item_class(member: &ReflectionMember<'_>) -> Option<String> {
    let item = array_item_type(&doc_block_type(member)?)?;
    Some(resolve_class_name(&item, member))
}

/// `docBlockType($reflector)`: the raw `PHPDoc` type of a member (the
/// `@param` or `@var` tag).
fn doc_block_type(member: &ReflectionMember<'_>) -> Option<String> {
    let parameter = member.parameter();
    let doc_comment = parameter.doc_comment.as_deref().unwrap_or_default();
    if member.is_parameter() {
        return param_tag(doc_comment, member.get_name());
    }

    // A promoted property may instead be documented on the constructor's @param.
    var_tag(doc_comment).or_else(|| {
        let constructor = parameter.constructor_doc_comment.as_deref()?;
        param_tag(constructor, member.get_name())
    })
}

fn group(captures: &Captures<'_, str>, index: usize) -> Option<String> {
    Some(captures.get(index)?.as_str().to_owned())
}

fn first(pattern: &Pattern, text: &str) -> Option<String> {
    group(&pattern.as_ref()?.captures(text).ok()??, 1)
}

/// `paramTag($docComment, $name)`.
fn param_tag(doc_comment: &str, name: &str) -> Option<String> {
    PARAM_TAG
        .as_ref()?
        .captures_iter(doc_comment)
        .map_while(Result::ok)
        .find(|captures| captures.get(2).is_some_and(|m| m.as_str() == name))
        .and_then(|captures| group(&captures, 1))
}

/// `varTag($docComment)`.
fn var_tag(doc_comment: &str) -> Option<String> {
    first(&VAR_TAG, doc_comment)
}

/// `arrayItemType($type)`: the item type of an array shape (`Foo[]`,
/// `list<Foo>`, `array<int, Foo>`, `non-empty-list<Foo>`, ...).
/// `iterable<Foo>` is intentionally left out.
fn array_item_type(ty: &str) -> Option<String> {
    // Drop nullability so "?Foo[]", "Foo[]|null" and "null|Foo[]" are all handled.
    let ty = NULLABILITY.as_ref()?.replace_all(ty, "");
    let ty = ty.trim();

    first(&ARRAY_SUFFIX, ty).or_else(|| first(&GENERIC, ty))
}

/// `resolveClassName($name, $reflector)`: a class name used in a doc
/// comment as its fully-qualified form.
fn resolve_class_name(name: &str, member: &ReflectionMember<'_>) -> String {
    if name.starts_with('\\') {
        return name.trim_start_matches('\\').to_owned();
    }

    let Some(file) = &member.parameter().file else {
        return name.to_owned();
    };

    let alias = name.split('\\').next().unwrap_or_default();
    let lower = alias.to_lowercase();
    if let Some((_, class)) = file.uses.iter().find(|(a, _)| *a == lower) {
        return format!("{class}{}", &name[alias.len()..]);
    }

    if file.namespace.is_empty() {
        name.to_owned()
    } else {
        format!("{}\\{name}", file.namespace)
    }
}
