//! Port of Symfony\Component\Routing\Loader\AttributeFileLoader.php:
//! loads the routes of the attributes of the class a PHP file declares
//! (feature `attribute`).
//!
//! `findClass()` reads the file's tokens as PHP's `token_get_all()`
//! gives them ([`crate::php_tokens`]); the class is then read from the
//! class loader's registry. The `ReflectionClassResource` upstream adds
//! is not added (see [`super::attribute_class_loader`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/AttributeFileLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::file_locator::{FileLocatorInterface, Located};
use symfony_config::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};
use symfony_config::{Class as ConfigClass, Error as ConfigError};

use super::attribute_class_loader::{AttributeClassLoader, AttributeClassLoaderSubclass};
use super::php_file_loader::no_type;
use super::{cfg, string_of};
use crate::exception::{Class, Error};
use crate::php_tokens::{Kind, Token, token_get_all};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `AttributeFileLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\AttributeFileLoader";

/// `AttributeFileLoader`.
pub struct AttributeFileLoader<S: AttributeClassLoaderSubclass + 'static> {
    file: FileLoader,
    loader: Arc<AttributeClassLoader<S>>,
}

impl<S: AttributeClassLoaderSubclass + 'static> AttributeFileLoader<S> {
    /// `new AttributeFileLoader($locator, $loader)`.
    pub fn new(
        locator: Arc<dyn FileLocatorInterface>,
        loader: Arc<AttributeClassLoader<S>>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, None, this),
                loader,
            }
        })
    }

    /// The class loader.
    pub fn class_loader(&self) -> &Arc<AttributeClassLoader<S>> {
        &self.loader
    }

    /// `load($file, $type)`: the routes of the class the file declares,
    /// `None` for an abstract class.
    ///
    /// # Errors
    ///
    /// The file is not found or holds no PHP code; the class loader's
    /// errors.
    pub fn load_file(
        &self,
        file: &Value,
        r#type: Option<&[u8]>,
    ) -> Result<Option<RouteCollection>, ConfigError> {
        let name = string_of(
            file,
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let path = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };

        let mut collection = RouteCollection::new();
        if let Some(class) = find_class_in(&path).map_err(cfg)? {
            match class_routes(&self.loader, &class, r#type)? {
                Some(loaded) => collection.add_collection(loaded),
                None => return Ok(None),
            }
        }
        Ok(Some(collection))
    }
}

/// The routes of a class `findClass()` found: `None` for an abstract
/// class (`new \ReflectionClass($class)` first, which throws for a
/// class that does not exist).
pub(crate) fn class_routes<S: AttributeClassLoaderSubclass + 'static>(
    loader: &AttributeClassLoader<S>,
    class: &[u8],
    r#type: Option<&[u8]>,
) -> Result<Option<RouteCollection>, ConfigError> {
    let class_name = String::from_utf8_lossy(class).into_owned();
    let reflected = loader
        .classes()
        .reflect(&class_name)
        .map_err(|message| cfg(Error::new(Class::PhpError, message)))?
        .ok_or_else(|| {
            ConfigError::new(
                ConfigClass::Other {
                    class: "ReflectionException".to_owned(),
                    exception: true,
                },
                format!("Class \"{class_name}\" does not exist"),
            )
        })?;
    if reflected.is_abstract {
        return Ok(None);
    }
    loader
        .load_class_typed(class, r#type)
        .map_err(cfg)
        .map(Some)
}

/// `findClass($file)` of the file at `path`.
///
/// # Errors
///
/// Upstream's `\InvalidArgumentException` for a file without PHP code.
pub fn find_class_in(path: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    // file_get_contents() of an unreadable file warns and returns false:
    // no tokens.
    let contents = php2rs_compatibility_tools::value::path::to_path(path)
        .and_then(|p| std::fs::read(p).ok())
        .unwrap_or_default();
    find_class(path, &contents)
}

/// The namespace `findClass()` has read: `false`, `true` (the keyword
/// seen), or the name.
enum Namespace {
    False,
    True,
    Name(Vec<u8>),
}

/// `findClass($file)` of a file's contents.
///
/// # Errors
///
/// Upstream's `\InvalidArgumentException` for a file without PHP code.
pub fn find_class(file: &[u8], contents: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let mut class = false;
    let mut namespace = Namespace::False;
    let tokens = token_get_all(contents);

    if let [Token::Named(Kind::InlineHtml, _)] = tokens.as_slice() {
        return Err(Error::new(
            Class::PhpInvalidArgument,
            format!(
                "The file \"{}\" does not contain PHP code. Did you forget to add the \"<?php\" start tag at the beginning of the file?",
                String::from_utf8_lossy(file)
            ),
        ));
    }

    let is_ns = |token: &Token<'_>| {
        matches!(
            token,
            Token::Named(Kind::NsSeparator | Kind::String | Kind::NameQualified, _)
        )
    };
    let mut i = 0;
    while i < tokens.len() {
        let mut token = &tokens[i];
        let Token::Named(kind, text) = token else {
            i += 1;
            continue;
        };

        if class && *kind == Kind::String {
            let prefix: &[u8] = match &namespace {
                Namespace::False => b"",
                Namespace::True => b"1",
                Namespace::Name(name) => name,
            };
            return Ok(Some([prefix, b"\\", text].concat()));
        }

        if matches!(namespace, Namespace::True) && is_ns(token) {
            let mut name = text.to_vec();
            i += 1;
            while let Some(next @ Token::Named(_, text)) = tokens.get(i) {
                if !is_ns(next) {
                    break;
                }
                name.extend_from_slice(text);
                i += 1;
            }
            namespace = Namespace::Name(name);
            match tokens.get(i) {
                Some(next) => token = next,
                None => break,
            }
        }

        if let Token::Named(Kind::Class, _) = token {
            // Skip usage of ::class constant and anonymous classes
            let mut skip_class_token = false;
            let mut j = i;
            while j > 1 {
                j -= 1;
                match &tokens[j] {
                    Token::Char(c) => {
                        if matches!(c, b'(' | b',') {
                            skip_class_token = true;
                        }
                        break;
                    }
                    Token::Named(Kind::DoubleColon | Kind::New, _) => {
                        skip_class_token = true;
                        break;
                    }
                    Token::Named(Kind::Whitespace | Kind::DocComment | Kind::Comment, _) => {}
                    Token::Named(..) => break,
                }
            }
            if !skip_class_token {
                class = true;
            }
        }

        if let Token::Named(Kind::Namespace, _) = token {
            namespace = Namespace::True;
        }
        i += 1;
    }

    Ok(None)
}

impl<S: AttributeClassLoaderSubclass + 'static> LoaderInterface for AttributeFileLoader<S> {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, ConfigError> {
        Ok(self
            .load_file(resource, r#type)?
            .map_or(Value::Null, |c| RouteCollectionObject::new(c).to_value()))
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        matches!(resource, Value::String(s) if php2rs_compatibility_tools::value::path::pathinfo_extension(s.as_bytes()) == b"php")
            && (no_type(r#type) || r#type == Some(b"attribute"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
