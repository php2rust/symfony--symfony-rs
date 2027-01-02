//! Port of Symfony\Component\Translation\Util\ArrayConverter.php: flat
//! messages (`foo.bar`) expanded to a tree, as the YAML dumper writes them
//! with `as_tree`. A key that would put a message and a subtree at the same
//! place keeps the rest of its dotted path as one key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Util/ArrayConverter.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `ArrayConverter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArrayConverter;

fn key_string(key: &Key) -> Vec<u8> {
    key.bytes().into_owned()
}

/// The value at `path`, if every step is an array that has it.
fn get<'a>(tree: &'a PhpArray, path: &[Key]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let value = tree.get(first)?;
    if rest.is_empty() {
        return Some(value);
    }
    match value {
        Value::Array(array) => get(array, rest),
        _ => None,
    }
}

/// `&$tree[$a][$b]...`: each step made an array where it is not one yet.
fn slot<'a>(tree: &'a mut PhpArray, path: &[Key]) -> &'a mut Value {
    let (first, rest) = path
        .split_first()
        .unwrap_or_else(|| unreachable!("a path has at least one part"));
    if !tree.contains_key(first) {
        tree.insert(first.clone(), Value::Null);
    }
    let value = tree
        .get_mut(first)
        .unwrap_or_else(|| unreachable!("the key was just inserted"));
    if rest.is_empty() {
        return value;
    }
    if !matches!(value, Value::Array(_)) {
        *value = Value::Array(PhpArray::new());
    }
    let Value::Array(array) = value else {
        unreachable!("the value was just made an array")
    };
    slot(array, rest)
}

/// The array at `path` (`$tree` itself for an empty path), made one where
/// it is not.
fn array_at<'a>(tree: &'a mut PhpArray, path: &[Key]) -> &'a mut PhpArray {
    if path.is_empty() {
        return tree;
    }
    let value = slot(tree, path);
    if !matches!(value, Value::Array(_)) {
        *value = Value::Array(PhpArray::new());
    }
    let Value::Array(array) = value else {
        unreachable!("the value was just made an array")
    };
    array
}

impl ArrayConverter {
    /// `expandToTree($messages)`.
    pub fn expand_to_tree(messages: &PhpArray) -> PhpArray {
        let mut tree = PhpArray::new();

        for (id, value) in messages.iter() {
            let path = Self::get_element_by_path(&mut tree, &Self::get_key_parts(&key_string(id)));
            if !path.is_empty() {
                *slot(&mut tree, &path) = value.clone();
            }
        }

        tree
    }

    /// `getElementByPath($tree, $parts)`: the path of the element.
    fn get_element_by_path(tree: &mut PhpArray, parts: &[Vec<u8>]) -> Vec<Key> {
        let mut elem: Vec<Key> = Vec::new();
        let mut parent_of_elem: Option<Vec<Key>> = None;
        let mut last_part: Vec<u8> = Vec::new();

        for (i, part) in parts.iter().enumerate() {
            last_part.clone_from(part);
            let mut child = elem.clone();
            child.push(Key::from_bytes(part));
            if matches!(get(tree, &child), Some(Value::String(_))) {
                /* Process next case:
                 *    'foo': 'test1',
                 *    'foo.bar': 'test2'
                 *
                 * $tree['foo'] was string before we found array {bar: test2}.
                 *  Treat new element as string too, e.g. add $tree['foo.bar'] = 'test2';
                 */
                elem.push(Key::from_bytes(&parts[i..].join(&b'.')));
                break;
            }

            parent_of_elem = Some(elem.clone());
            elem = child;
        }

        if let (Some(Value::Array(node)), Some(parent)) = (get(tree, &elem), &parent_of_elem)
            && !node.is_empty()
        {
            /* Process next case:
             *    'foo.bar': 'test1'
             *    'foo': 'test2'
             *
             * $tree['foo'] was array = {bar: 'test1'} before we found string constant `foo`.
             * Cancel treating $tree['foo'] as array and cancel back it expansion,
             *  e.g. make it $tree['foo.bar'] = 'test1' again.
             */
            let node = node.clone();
            Self::cancel_expand(array_at(tree, parent), &last_part, &node);
        }

        elem
    }

    /// `cancelExpand($tree, $prefix, $node)`.
    fn cancel_expand(tree: &mut PhpArray, prefix: &[u8], node: &PhpArray) {
        let mut prefix = prefix.to_vec();
        prefix.push(b'.');

        for (id, value) in node.iter() {
            let mut key = prefix.clone();
            key.extend_from_slice(&key_string(id));
            match value {
                Value::String(_) => tree.insert(Key::from_bytes(&key), value.clone()),
                Value::Array(child) => Self::cancel_expand(tree, &key, child),
                _ => {}
            }
        }
    }

    /// `getKeyParts($key)`.
    fn get_key_parts(key: &[u8]) -> Vec<Vec<u8>> {
        if key.windows(2).any(|pair| pair == b"..") {
            return vec![key.to_vec()];
        }

        let parts: Vec<&[u8]> = key.split(|b| *b == b'.').collect();
        let parts_count = parts.len();

        let mut result = Vec::new();
        let mut buffer: Vec<u8> = Vec::new();

        for (index, part) in parts.iter().enumerate() {
            if index == 0 && part.is_empty() {
                buffer = b".".to_vec();

                continue;
            }

            if index == parts_count - 1 && part.is_empty() {
                buffer.push(b'.');
                result.push(buffer.clone());

                continue;
            }

            if parts.get(index + 1).is_some_and(|next| next.is_empty()) {
                buffer.extend_from_slice(part);

                continue;
            }

            // `if ($buffer)`: '' and '0' are false
            if !buffer.is_empty() && buffer != b"0" {
                let mut joined = std::mem::take(&mut buffer);
                joined.extend_from_slice(part);
                result.push(joined);

                continue;
            }

            result.push(part.to_vec());
        }

        result
    }
}
