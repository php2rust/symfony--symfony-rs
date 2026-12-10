//! Port of Symfony\Component\Routing\Matcher\Dumper\StaticPrefixCollection.php:
//! the prefix tree of routes, in their order, that
//! [`CompiledUrlMatcherDumper`] builds its regular expressions from.
//!
//! An item is any value (`T`): upstream stores arrays; the dumper stores
//! `[$name, $route]` pairs, which [`StaticPrefixCollection::populate_collection`]
//! adds back to a [`RouteCollection`].
//!
//! `getCommonPrefix()` keeps a sub-pattern in a common prefix only when it
//! is `([...]++)` or when `(?<!sub-pattern)` compiles. PHP 8.4's PCRE2
//! (10.44) refuses a lookbehind whose length is not limited, or a branch
//! longer than 255 characters when its length varies; `lookbehind_compiles()`
//! applies those rules to the sub-pattern, since the translated regex
//! engine has other lookbehind limits.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/Dumper/StaticPrefixCollection.php
//!
//! [`CompiledUrlMatcherDumper`]: crate::compiled_url_matcher_dumper::CompiledUrlMatcherDumper

use php_value::PhpString;

use crate::route::Route;
use crate::route_collection::RouteCollection;

/// An item of a [`StaticPrefixCollection`]: a route, or a group of routes
/// with a common prefix.
#[derive(Debug, Clone)]
pub enum Item<T> {
    Route(T),
    Collection(StaticPrefixCollection<T>),
}

/// `StaticPrefixCollection`.
#[derive(Debug, Clone)]
pub struct StaticPrefixCollection<T> {
    prefix: Vec<u8>,
    static_prefixes: Vec<Vec<u8>>,
    prefixes: Vec<Vec<u8>>,
    items: Vec<Item<T>>,
}

impl<T> Default for StaticPrefixCollection<T> {
    fn default() -> Self {
        Self::new(b"/")
    }
}

impl<T> StaticPrefixCollection<T> {
    /// `new StaticPrefixCollection($prefix)`.
    pub fn new(prefix: &[u8]) -> Self {
        Self {
            prefix: prefix.to_vec(),
            static_prefixes: Vec::new(),
            prefixes: Vec::new(),
            items: Vec::new(),
        }
    }

    /// `getPrefix()`.
    pub fn prefix(&self) -> &[u8] {
        &self.prefix
    }

    /// `getRoutes()`.
    pub fn routes(&self) -> &[Item<T>] {
        &self.items
    }

    /// `addRoute($prefix, $route)`: adds a route to a group.
    pub fn add_route(&mut self, prefix: &[u8], route: Item<T>) {
        let (prefix, static_prefix) = self.common_prefix(prefix, prefix);

        for i in (0..self.items.len()).rev() {
            let (common_prefix, common_static_prefix) =
                self.common_prefix(&prefix, &self.prefixes[i]);

            if self.prefix == common_prefix {
                // the new route and a previous one have no common prefix, let's see if they are exclusive to each others

                if self.prefix != static_prefix && self.prefix != self.static_prefixes[i] {
                    // the new route and the previous one have exclusive static prefixes
                    continue;
                }

                if self.prefix == static_prefix && self.prefix == self.static_prefixes[i] {
                    // the new route and the previous one have no static prefix
                    break;
                }

                if self.prefixes[i] != self.static_prefixes[i]
                    && self.prefix == self.static_prefixes[i]
                {
                    // the previous route is non-static and has no static prefix
                    break;
                }

                if prefix != static_prefix && self.prefix == static_prefix {
                    // the new route is non-static and has no static prefix
                    break;
                }

                continue;
            }

            if matches!(self.items[i], Item::Collection(_)) && self.prefixes[i] == common_prefix {
                // the new route is a child of a previous one, let's nest it
                if let Item::Collection(item) = &mut self.items[i] {
                    item.add_route(&prefix, route);
                }
            } else {
                // the new route and a previous one have a common prefix, let's merge them
                let mut child = Self::new(&common_prefix);
                let first = child.common_prefix(&self.prefixes[i], &self.prefixes[i]);
                let second = child.common_prefix(&prefix, &prefix);
                child.prefixes = vec![first.0, second.0];
                child.static_prefixes = vec![first.1, second.1];
                let previous =
                    std::mem::replace(&mut self.items[i], Item::Collection(Self::new(b"")));
                child.items = vec![previous, route];

                self.static_prefixes[i] = common_static_prefix;
                self.prefixes[i] = common_prefix;
                self.items[i] = Item::Collection(child);
            }

            return;
        }

        // No optimised case was found, in this case we simple add the route for possible
        // grouping when new routes are added.
        self.static_prefixes.push(static_prefix);
        self.prefixes.push(prefix);
        self.items.push(route);
    }

    /// `getCommonPrefix($prefix, $anotherPrefix)`: the full and static
    /// common prefixes between two route patterns. The static prefix stops
    /// at last at the first opening bracket.
    fn common_prefix(&self, prefix: &[u8], another_prefix: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let base_length = self.prefix.len();
        let end = prefix.len().min(another_prefix.len());
        let mut static_length: Option<usize> = None;
        let mut i = base_length;
        'outer: while i < end && prefix[i] == another_prefix[i] {
            if prefix[i] == b'(' {
                static_length.get_or_insert(i);
                let mut j = 1 + i;
                let mut n = 1;
                while j < end && 0 < n {
                    if prefix[j] != another_prefix[j] {
                        break 'outer;
                    }
                    if prefix[j] == b'(' {
                        n += 1;
                    } else if prefix[j] == b')' {
                        n -= 1;
                    } else if prefix[j] == b'\\' {
                        j += 1;
                        if j == end || prefix[j] != another_prefix[j] {
                            j -= 1;
                            break;
                        }
                    }
                    j += 1;
                }
                if 0 < n {
                    break;
                }
                let at = |s: &[u8]| s.get(j).copied();
                if (at(prefix) == Some(b'?') || at(another_prefix) == Some(b'?'))
                    && at(prefix) != at(another_prefix)
                {
                    break;
                }
                let sub_pattern = &prefix[i..j];
                if prefix != another_prefix
                    && !is_possessive_class(sub_pattern)
                    && !lookbehind_compiles(sub_pattern)
                {
                    // sub-patterns of variable length are not considered as common prefixes because their greediness would break in-order matching
                    break;
                }
                i = j - 1;
            } else if prefix[i] == b'\\' {
                i += 1;
                if i == end || prefix[i] != another_prefix[i] {
                    i -= 1;
                    break;
                }
            }
            i += 1;
        }
        if i < end && prefix[i] >> 6 == 0b10 && is_utf8(prefix, another_prefix) {
            // Prevent cutting in the middle of an UTF-8 characters
            loop {
                i -= 1;
                if prefix[i] >> 6 != 0b10 {
                    break;
                }
            }
        }

        let static_end = static_length.unwrap_or(i).min(prefix.len());
        (
            prefix[..i.min(prefix.len())].to_vec(),
            prefix[..static_end].to_vec(),
        )
    }
}

impl StaticPrefixCollection<(PhpString, Route)> {
    /// `populateCollection($routes)`: the nested routes, back in a
    /// collection, in order.
    pub fn populate_collection(self, routes: &mut RouteCollection) {
        for item in self.items {
            match item {
                Item::Collection(collection) => collection.populate_collection(routes),
                Item::Route((name, route)) => routes.add(name, route, 0),
            }
        }
    }
}

/// `preg_match('//u', $prefix.' '.$anotherPrefix)`.
fn is_utf8(prefix: &[u8], another_prefix: &[u8]) -> bool {
    std::str::from_utf8(prefix).is_ok() && std::str::from_utf8(another_prefix).is_ok()
}

/// `preg_match('/^\(\[[^\]]++\]\+\+\)$/', $subPattern)`.
fn is_possessive_class(sub_pattern: &[u8]) -> bool {
    let Some(inner) = sub_pattern
        .strip_prefix(b"([")
        .and_then(|s| s.strip_suffix(b"]++)"))
    else {
        return false;
    };
    // a final "\n" is allowed before "$" without the D modifier
    !inner.is_empty() && !inner.contains(&b']')
}

/// The longest lookbehind branch whose length may vary (PCRE2's
/// `MAX_VARLOOKBEHIND` default).
const MAX_VARIABLE_LOOKBEHIND: usize = 255;

/// `preg_match('{(?<!'.$subPattern.')}', '')` compiles: the sub-pattern's
/// length is limited, and is at most 255 characters if it varies.
fn lookbehind_compiles(sub_pattern: &[u8]) -> bool {
    let mut parser = Lengths {
        p: sub_pattern,
        pos: 0,
    };
    match parser.alternation() {
        Some((min, max)) => {
            parser.pos == sub_pattern.len() && (min == max || max <= MAX_VARIABLE_LOOKBEHIND)
        }
        None => false,
    }
}

/// The shortest and longest length a pattern matches, `None` when the
/// longest is not limited (or the pattern is not understood).
struct Lengths<'a> {
    p: &'a [u8],
    pos: usize,
}

impl Lengths<'_> {
    fn peek(&self) -> Option<u8> {
        self.p.get(self.pos).copied()
    }

    /// Alternatives up to `)` or the end.
    fn alternation(&mut self) -> Option<(usize, usize)> {
        let mut result = self.sequence()?;
        while self.peek() == Some(b'|') {
            self.pos += 1;
            let (min, max) = self.sequence()?;
            result = (result.0.min(min), result.1.max(max));
        }
        Some(result)
    }

    fn sequence(&mut self) -> Option<(usize, usize)> {
        let (mut min, mut max) = (0usize, 0usize);
        while let Some(c) = self.peek() {
            if c == b'|' || c == b')' {
                break;
            }
            let atom = self.atom()?;
            let (lo, hi) = self.quantifier();
            min = min.saturating_add(atom.0.saturating_mul(lo));
            max = max.saturating_add(atom.1.saturating_mul(hi?));
        }
        Some((min, max))
    }

    /// One atom's lengths.
    fn atom(&mut self) -> Option<(usize, usize)> {
        let c = self.peek()?;
        self.pos += 1;
        match c {
            b'(' => {
                let assertion = if self.peek() == Some(b'?') {
                    self.pos += 1;
                    match self.peek()? {
                        b':' | b'>' | b'|' => {
                            self.pos += 1;
                            false
                        }
                        b'=' | b'!' => {
                            self.pos += 1;
                            true
                        }
                        b'<' if matches!(self.p.get(self.pos + 1), Some(b'=' | b'!')) => {
                            self.pos += 2;
                            true
                        }
                        b'P' | b'<' | b'\'' => {
                            let close = if self.peek() == Some(b'\'') {
                                b'\''
                            } else {
                                b'>'
                            };
                            while self.peek()? != close {
                                self.pos += 1;
                            }
                            self.pos += 1;
                            false
                        }
                        _ => return None,
                    }
                } else {
                    false
                };
                let inner = self.alternation()?;
                if self.peek() != Some(b')') {
                    return None;
                }
                self.pos += 1;
                Some(if assertion { (0, 0) } else { inner })
            }
            b'[' => {
                if self.peek() == Some(b'^') {
                    self.pos += 1;
                }
                if self.peek() == Some(b']') {
                    self.pos += 1;
                }
                loop {
                    match self.peek()? {
                        b']' => break,
                        b'\\' => self.pos += 2,
                        b'[' if self.p.get(self.pos + 1) == Some(&b':') => {
                            while self.peek()? != b']' {
                                self.pos += 1;
                            }
                            self.pos += 1;
                        }
                        _ => self.pos += 1,
                    }
                }
                self.pos += 1;
                Some((1, 1))
            }
            b'\\' => {
                let e = self.peek()?;
                self.pos += 1;
                match e {
                    // assertions
                    b'b' | b'B' | b'A' | b'z' | b'Z' | b'G' => Some((0, 0)),
                    // back references
                    b'1'..=b'9' | b'g' | b'k' => None,
                    _ => Some((1, 1)),
                }
            }
            b'^' | b'$' => Some((0, 0)),
            _ => Some((1, 1)),
        }
    }

    /// A quantifier's repetition counts; `None` inside for unlimited.
    fn quantifier(&mut self) -> (usize, Option<usize>) {
        let counts = match self.peek() {
            Some(b'*') => {
                self.pos += 1;
                (0, None)
            }
            Some(b'+') => {
                self.pos += 1;
                (1, None)
            }
            Some(b'?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some(b'{') => match self.braces() {
                Some(counts) => counts,
                None => return (1, Some(1)),
            },
            _ => return (1, Some(1)),
        };
        // lazy or possessive
        if matches!(self.peek(), Some(b'?' | b'+')) {
            self.pos += 1;
        }
        counts
    }

    /// `{n}`, `{n,}` or `{n,m}`; `None` (nothing read) when the brace does
    /// not start a quantifier.
    fn braces(&mut self) -> Option<(usize, Option<usize>)> {
        let rest = &self.p[self.pos..];
        let close = rest.iter().position(|&b| b == b'}')?;
        let body = std::str::from_utf8(&rest[1..close]).ok()?;
        let (min, max) = match body.split_once(',') {
            None => {
                let n = body.parse().ok()?;
                (n, Some(n))
            }
            Some((min, "")) => (min.parse().ok()?, None),
            Some((min, max)) => (min.parse().ok()?, Some(max.parse().ok()?)),
        };
        self.pos += close + 1;
        Some((min, max))
    }
}
