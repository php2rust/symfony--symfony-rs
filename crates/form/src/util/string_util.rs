//! Port of Symfony\Component\Form\Util\StringUtil.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/StringUtil.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::PhpString;

/// `StringUtil`: static methods only, as upstream.
#[derive(Debug)]
pub struct StringUtil {
    _private: (),
}

/// `preg_replace($pattern, $replacement, $subject)`, `None` where PHP
/// returns `null` (the pattern or the subject is refused).
fn preg_replace(pattern: &[u8], replacement: &[u8], subject: &[u8]) -> Option<Vec<u8>> {
    Pcre::new(pattern).ok()?.replace(subject, replacement).ok()
}

impl StringUtil {
    /// `StringUtil::trim($string)`: removes leading and trailing Unicode
    /// separators, control and format characters; PHP's `trim()` when the
    /// string is not valid UTF-8.
    pub fn trim(string: &[u8]) -> PhpString {
        if let Some(result) =
            preg_replace(br"/^[\pZ\p{Cc}\p{Cf}]+|[\pZ\p{Cc}\p{Cf}]+$/u", b"", string)
        {
            return PhpString::from(result);
        }

        PhpString::from(php2rs_compatibility_tools::value::string::trim(string))
    }

    /// `StringUtil::normalizeNewlines($string)`.
    pub fn normalize_newlines(string: &[u8]) -> PhpString {
        let mut out = Vec::with_capacity(string.len());
        let mut i = 0;
        while i < string.len() {
            if string[i] == b'\r' {
                out.push(b'\n');
                if string.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            } else {
                out.push(string[i]);
            }
            i += 1;
        }
        PhpString::from(out)
    }

    /// `StringUtil::fqcnToBlockPrefix($fqcn)`: the class's short name,
    /// without a `Type` suffix, in snake case.
    pub fn fqcn_to_block_prefix(fqcn: &[u8]) -> Option<PhpString> {
        // Non-greedy ("+?") to match "type" suffix, if present
        let pattern = Pcre::new(br"~([^\\]+?)(type)?$~i").ok()?;
        let groups = pattern.captures_from(fqcn, 0).ok()??;
        let (start, end) = groups.get(1).copied().flatten()?;
        let name = &fqcn[start..end];
        let name = preg_replace(br"/([A-Z]+)([A-Z][a-z])/", br"\1_\2", name)?;
        let name = preg_replace(br"/([a-z\d])([A-Z])/", br"\1_\2", &name)?;
        Some(PhpString::from(name.to_ascii_lowercase()))
    }
}
