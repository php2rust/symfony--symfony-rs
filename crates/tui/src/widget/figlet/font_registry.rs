//! `Symfony\Component\Tui\Widget\Figlet\FontRegistry`: the `FIGlet` fonts
//! by name, the bundled ones and those registered, loaded on first use.
//!
//! The bundled fonts are compiled in; upstream reads them from the
//! package's `fonts` directory.
//!
//! Upstream: symfony/tui Widget/Figlet/FontRegistry.php
#![expect(
    clippy::disallowed_types,
    reason = "a loaded font is shared by the registry's cache and the renderers"
)]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use indexmap::IndexMap;

use super::FigletFont;
use crate::{Exception, Result};

/// The bundled fonts, in upstream's order.
const BUNDLED_FONTS: [(&str, &[u8]); 5] = [
    ("big", include_bytes!("fonts/big.flf")),
    ("small", include_bytes!("fonts/small.flf")),
    ("slant", include_bytes!("fonts/slant.flf")),
    ("standard", include_bytes!("fonts/standard.flf")),
    ("mini", include_bytes!("fonts/mini.flf")),
];

/// Where a font is read from.
#[derive(Debug, Clone)]
enum Source {
    Bundled(&'static [u8]),
    Path(PathBuf),
}

/// `FontRegistry`.
#[derive(Debug)]
pub struct FontRegistry {
    paths: RefCell<IndexMap<String, Source>>,
    fonts: RefCell<IndexMap<String, Rc<FigletFont>>>,
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FontRegistry {
    /// `new FontRegistry()`: the bundled fonts.
    #[must_use]
    pub fn new() -> Self {
        Self {
            paths: RefCell::new(
                BUNDLED_FONTS
                    .iter()
                    .map(|&(name, data)| (name.to_owned(), Source::Bundled(data)))
                    .collect(),
            ),
            fonts: RefCell::new(IndexMap::new()),
        }
    }

    /// Register a font file under a name, replacing a font of that name.
    pub fn register(&self, name: impl Into<String>, path: impl Into<PathBuf>) -> &Self {
        let name = name.into();
        self.fonts.borrow_mut().shift_remove(&name);
        self.paths
            .borrow_mut()
            .insert(name, Source::Path(path.into()));
        self
    }

    /// The font of that name, loaded on first use.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a name not registered, or a font
    /// that does not load.
    pub fn get(&self, name: &str) -> Result<Rc<FigletFont>> {
        if let Some(font) = self.fonts.borrow().get(name) {
            return Ok(Rc::clone(font));
        }

        let source = self.paths.borrow().get(name).cloned().ok_or_else(|| {
            let names: Vec<String> = self.get_names();
            Exception::InvalidArgument(format!(
                "Font \"{name}\" is not registered. Available fonts: \"{}\".",
                names.join("\", \"")
            ))
        })?;
        let font = Rc::new(match source {
            Source::Bundled(data) => FigletFont::parse(data)?,
            Source::Path(path) => FigletFont::load(&path)?,
        });
        self.fonts
            .borrow_mut()
            .insert(name.to_owned(), Rc::clone(&font));

        Ok(font)
    }

    /// `has()`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.paths.borrow().contains_key(name)
    }

    /// `getNames()`: the names, in the order registered.
    #[must_use]
    pub fn get_names(&self) -> Vec<String> {
        self.paths.borrow().keys().cloned().collect()
    }
}
