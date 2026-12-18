//! Port of the symfony/emoji component: `EmojiTransliterator`, which
//! turns emoji into their CLDR names (or GitHub, GitLab, Slack and text
//! short codes) and back, on the component's maps (`data/`, written from
//! `Resources/data/*.php` by `scripts/record.sh emoji`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod emoji_transliterator;
mod map;

pub use emoji_transliterator::{EmojiTransliterator, IntlError, IntlException, TransliterateError};
