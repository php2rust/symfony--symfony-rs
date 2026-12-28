//! Port of Symfony\Component\Translation\Extractor\PhpAstExtractor.php:
//! messages extracted from PHP files by visitors walking their syntax
//! tree. mago-syntax parses the files in place of nikic/php-parser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/PhpAstExtractor.php

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;

use super::php_ast::File;
use super::visitor::call_resolver::{CallResolver, ClassFinder};
use super::visitor::{ClassConstants, NodeVisitor, Scope, Target};
use super::{AbstractFileExtractor, ExtractorInterface, Resource};
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// The class constants a file may read (`getStringValue()`'s reflection):
/// `(class, constant)` to its value when it is a string.
pub type ConstantResolver = Arc<dyn Fn(&[u8], &[u8]) -> Option<Vec<u8>> + Send + Sync>;

static EXTRACTABLE: LazyLock<Result<Pcre, String>> = LazyLock::new(|| {
    Pcre::new(br"/\bt\(|->trans\(|TranslatableMessage|Symfony\\Component\\Validator\\Constraints/i")
        .map_err(|e| format!("{e:?}"))
});

/// `PhpAstExtractor`.
pub struct PhpAstExtractor {
    visitors: Vec<Arc<dyn NodeVisitor>>,
    prefix: Mutex<Vec<u8>>,
    constants: Option<ConstantResolver>,
    class_finder: Option<ClassFinder>,
}

impl std::fmt::Debug for PhpAstExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhpAstExtractor")
            .field("visitors", &self.visitors.len())
            .field("prefix", &String::from_utf8_lossy(&self.prefix()))
            .finish_non_exhaustive()
    }
}

impl PhpAstExtractor {
    /// `new PhpAstExtractor($visitors, $prefix)`.
    pub fn new(visitors: Vec<Arc<dyn NodeVisitor>>, prefix: &[u8]) -> Self {
        Self {
            visitors,
            prefix: Mutex::new(prefix.to_vec()),
            constants: None,
            class_finder: None,
        }
    }

    /// The classes PHP would find by reflection for a class constant
    /// (`Foo::BAR`) given as an argument.
    #[must_use]
    pub fn with_constants(mut self, constants: ConstantResolver) -> Self {
        self.constants = Some(constants);
        self
    }

    /// The file that declares a class, as PHP's autoloader finds it.
    /// Constants, types and the values returned by methods are read from
    /// it; messages only from files in the extracted paths. Without it, or
    /// for a class it does not know, a class `Foo\Bar` is looked for in
    /// the files `Bar.php` of the extracted paths.
    #[must_use]
    pub fn with_class_finder(mut self, class_finder: ClassFinder) -> Self {
        self.class_finder = Some(class_finder);
        self
    }

    fn prefix(&self) -> Vec<u8> {
        self.prefix
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn extract_file(
        &self,
        file: &PathBuf,
        catalogue: &MessageCatalogue,
        calls: &CallResolver,
    ) -> Result<(), Error> {
        let content = std::fs::read(file).map_err(|e| {
            Error::new(
                Class::PhpError,
                format!("file_get_contents({}): {e}", file.display()),
            )
        })?;
        let Some(nodes) = File::parse(file, &content) else {
            // ignore files with syntax errors, these should be fixed by using a linter
            return Ok(());
        };
        let nodes = Arc::new(nodes);
        let file_name = php2rs_compatibility_tools::value::path::from_path(file);
        let prefix = self.prefix();
        let target = Target {
            catalogue,
            file: &file_name,
            prefix: &prefix,
        };
        let constants: Option<ClassConstants<'_>> = self.constants.as_deref().map(|c| c as _);
        let visitors: Vec<_> = self
            .visitors
            .iter()
            .map(|visitor| (visitor, Scope::new(Arc::clone(&nodes), calls, constants)))
            .collect();
        for node in &nodes.nodes {
            for (visitor, scope) in &visitors {
                visitor.leave_node(node, scope, &target);
            }
        }
        Ok(())
    }
}

impl ExtractorInterface for PhpAstExtractor {
    fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error> {
        let paths = match resource {
            Resource::Path(path) => std::slice::from_ref(path),
            Resource::Paths(paths) => paths,
        };
        let extracted_paths = paths
            .iter()
            .filter_map(|path| {
                php2rs_compatibility_tools::value::path::to_path(path)?
                    .canonicalize()
                    .ok()
            })
            .collect();
        let calls = CallResolver::new(self.class_finder.clone(), extracted_paths);
        for file in self.extract_files(resource)? {
            self.extract_file(&file, catalogue, &calls)?;
        }
        Ok(())
    }

    fn set_prefix(&self, prefix: &str) {
        *self.prefix.lock().unwrap_or_else(PoisonError::into_inner) = prefix.as_bytes().to_vec();
    }
}

impl AbstractFileExtractor for PhpAstExtractor {
    fn can_be_extracted(&self, file: &[u8]) -> Result<bool, Error> {
        let path = php2rs_compatibility_tools::value::path::to_path(file).unwrap_or_default();
        if path.extension().is_none_or(|e| e != "php") || !self.is_file(file)? {
            return Ok(false);
        }
        let content = std::fs::read(&path).unwrap_or_default();
        let pattern = EXTRACTABLE
            .as_ref()
            .map_err(|e| Error::new(Class::Runtime, e.as_bytes()))?;
        pattern
            .is_match(&content)
            .map_err(|e| Error::new(Class::Runtime, e.0.as_bytes()))
    }

    fn extract_from_directory(&self, resource: &Resource) -> Result<Vec<PathBuf>, Error> {
        let Resource::Path(directory) = resource else {
            return Ok(Vec::new());
        };
        let mut finder = symfony_finder::Finder::new();
        finder.files().name("*.php");
        finder
            .r#in(directory.as_slice())
            .map_err(|e| Error::new(Class::InvalidArgument, e.to_string()))?;
        let mut files = Vec::new();
        for file in finder
            .get_iterator()
            .map_err(|e| Error::new(Class::InvalidArgument, e.to_string()))?
        {
            let file = file.map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
            files.push(
                php2rs_compatibility_tools::value::path::to_path(file.get_pathname())
                    .unwrap_or_default(),
            );
        }
        Ok(files)
    }
}
