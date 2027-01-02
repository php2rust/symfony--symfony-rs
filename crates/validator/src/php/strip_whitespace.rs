//! PHP's `php_strip_whitespace()`: the source of a PHP file without its
//! comments, and with each run of whitespace as one space. The tokens are
//! those of symfony-routing's [`token_get_all`].
//!
//! Written from PHP's answers on recorded inputs (`scripts/record.sh
//! validator-strip-whitespace`), not from php-src.
//!
//! Upstream: none

use symfony_routing::php_tokens::{Kind, Token, token_get_all};

/// `php_strip_whitespace()` of a file with this content.
pub fn php_strip_whitespace(source: &[u8]) -> Vec<u8> {
    let mut stripped = Vec::with_capacity(source.len());
    let mut after_space = false;
    for token in token_get_all(source) {
        match token {
            // a line comment's end of line is whitespace after it
            Token::Named(Kind::Comment, text)
                if !text.ends_with(b"\n") && !text.ends_with(b"\r") => {}
            Token::Named(Kind::DocComment, _) => {}
            Token::Named(Kind::Whitespace | Kind::Comment, _) => {
                if !after_space {
                    stripped.push(b' ');
                }
                after_space = true;
            }
            Token::Named(_, text) => {
                stripped.extend_from_slice(text);
                after_space = false;
            }
            Token::Char(char) => {
                stripped.push(char);
                after_space = false;
            }
        }
    }
    stripped
}
