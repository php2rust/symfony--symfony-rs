//! Port of Symfony\Component\VarDumper\Caster\LinkStub.php: a label
//! linking to a file (with a line) or a URL, with an ellipsis on the path
//! up to its Composer root.
//!
//! The vendor roots upstream finds from the `ComposerAutoloaderInit*`
//! classes do not exist here, so a file is never marked `inVendor`; the
//! Composer root is found by walking up to a `composer.json`, as upstream
//! does for other files.
//!
//! Upstream: symfony/var-dumper Caster/LinkStub.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::path::{dirname, is_separator, realpath, to_path};
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new LinkStub($label, $line, $href)`.
pub fn new(label: &[u8], line: i64, href: Option<&[u8]>) -> Arc<StubObject> {
    let mut stub = Stub {
        value: Value::String(PhpString::from(label)),
        ..Stub::default()
    };
    build(&mut stub, label, line, href);
    StubObject::new(Kind::LinkStub(false), stub)
}

fn build(stub: &mut Stub, label: &[u8], line: i64, href: Option<&[u8]>) {
    let mut label = label.to_vec();
    let mut href = href.map_or_else(|| label.clone(), <[u8]>::to_vec);

    if let Some(rest) = href.strip_prefix(b"file://") {
        let rest = rest.to_vec();
        if href == label {
            label = label[7..].to_vec();
        }
        href = rest;
    } else if href.windows(3).any(|w| w == b"://") {
        let scheme = href.split(|b| *b == b':').next().unwrap_or_default();
        if (scheme.eq_ignore_ascii_case(b"http") || scheme.eq_ignore_ascii_case(b"https"))
            && href[scheme.len()..].starts_with(b"://")
        {
            stub.attr
                .insert("href", Value::String(PhpString::from(href.as_slice())));
        }
        return;
    }

    let Some(path) = to_path(&href) else {
        return;
    };
    if !path.is_file() {
        return;
    }
    if line != 0 {
        stub.attr.insert("line", Value::Int(line));
    }
    let file = realpath(&href).unwrap_or_else(|| href.clone());
    stub.attr
        .insert("file", Value::String(PhpString::from(file.as_slice())));
    if !same_path(&label, &file) {
        return;
    }

    if let Some(root) = composer_root(&href) {
        let ellipsis = href.len() - root.len() + 1;
        stub.attr
            .insert("ellipsis", Value::Int(i64::try_from(ellipsis).unwrap_or(0)));
        stub.attr.insert("ellipsis-type", Value::from("path"));
        stub.attr.insert("ellipsis-tail", Value::Int(1));
    } else {
        let parts: Vec<&[u8]> = href.split(|b| is_separator(*b)).collect();
        if parts.len() > 3 {
            let tail: usize = parts[parts.len() - 2..].iter().map(|p| p.len()).sum();
            stub.attr
                .insert("ellipsis", Value::Int(i64::try_from(2 + tail).unwrap_or(0)));
            stub.attr.insert("ellipsis-type", Value::from("path"));
            stub.attr.insert("ellipsis-tail", Value::Int(1));
        }
    }
}

/// `$label === $file`: on Windows `realpath()` gives `/` here, so both
/// separators are equal there.
fn same_path(label: &[u8], file: &[u8]) -> bool {
    label.len() == file.len()
        && label
            .iter()
            .zip(file)
            .all(|(a, b)| a == b || (is_separator(*a) && is_separator(*b)))
}

/// `getComposerRoot()`: the closest directory above `file` holding a
/// `composer.json`, with a trailing separator; kept per directory.
fn composer_root(file: &[u8]) -> Option<Vec<u8>> {
    type Roots = HashMap<Vec<u8>, Option<Vec<u8>>>;
    static ROOTS: Mutex<Option<Roots>> = Mutex::new(None);
    let dir = dirname(file);
    let mut roots = ROOTS.lock().unwrap_or_else(PoisonError::into_inner);
    let roots = roots.get_or_insert_with(HashMap::new);
    if let Some(found) = roots.get(&dir) {
        return found.clone();
    }
    let mut parent = dir.clone();
    let found = loop {
        let composer = [parent.as_slice(), b"/composer.json"].concat();
        if to_path(&composer).is_some_and(|p| p.is_file()) {
            let mut root = parent;
            root.push(b'/');
            break Some(root);
        }
        if !to_path(&parent).is_some_and(|p| p.exists()) {
            // open_basedir restriction in effect
            let mut root = parent;
            root.push(b'/');
            break Some(root);
        }
        let up = dirname(&parent);
        if up == parent {
            break None;
        }
        parent = up;
    };
    roots.insert(dir, found.clone());
    found
}
