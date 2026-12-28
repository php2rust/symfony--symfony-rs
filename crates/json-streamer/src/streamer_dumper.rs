//! Port of symfony/json-streamer StreamerDumper.php.
//!
//! The generated stream writers and readers are PHP files, written as
//! upstream writes them. The Rust streams do not run them: they read the
//! same data model (see the crate README). Without a config cache
//! factory, a file is written once, when it does not exist. With one
//! (feature `config`), the file is written when the cache is not fresh,
//! with its `.meta` files: a `ReflectionClassResource` for each class the
//! type needs (`getResourceClassNames()`), read from the class table
//! (the files of the class, its parents, traits and interfaces; the
//! signature is fixed at build time, PLAN.md decision 17).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer StreamerDumper.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_type_info::Type;

#[cfg(feature = "config")]
use crate::mapping::Context;
use crate::mapping::PropertyMetadataLoaderInterface;
use crate::{Error, Result};

/// A config cache factory the dumper writes through.
#[cfg(feature = "config")]
pub type CacheFactory = Arc<dyn symfony_config::ConfigCacheFactoryInterface + Send + Sync>;

/// Dumps generated code to a path.
pub struct StreamerDumper {
    #[cfg_attr(
        not(feature = "config"),
        expect(dead_code, reason = "read for the config cache's resources")
    )]
    property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
    cache_dir: Vec<u8>,
    #[cfg(feature = "config")]
    cache_factory: Option<CacheFactory>,
}

/// A config error as the PHP exception it is.
#[cfg(feature = "config")]
fn config_error(error: &symfony_config::Error) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
        error.get_code(),
    ))
}

fn io_error(path: &[u8], error: &std::io::Error) -> Error {
    Error::php(Thrown::new(
        "Symfony\\Component\\Filesystem\\Exception\\IOException",
        format!(
            "Failed to write file \"{}\": {error}",
            String::from_utf8_lossy(path)
        ),
        0,
    ))
}

impl StreamerDumper {
    /// The version of the generated code, hashed into the names of the
    /// generated files: each version only loads the files it generated.
    pub const FORMAT_VERSION: &'static str = "8.2";

    /// `new StreamerDumper($propertyMetadataLoader, $cacheDir)`.
    pub fn new(
        property_metadata_loader: Arc<dyn PropertyMetadataLoaderInterface>,
        cache_dir: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            property_metadata_loader,
            cache_dir: cache_dir.into(),
            #[cfg(feature = "config")]
            cache_factory: None,
        }
    }

    /// `new StreamerDumper($propertyMetadataLoader, $cacheDir,
    /// $cacheFactory)`.
    #[cfg(feature = "config")]
    #[must_use]
    pub fn with_cache_factory(mut self, cache_factory: Option<CacheFactory>) -> Self {
        self.set_cache_factory(cache_factory);
        self
    }

    #[cfg(feature = "config")]
    pub(crate) fn set_cache_factory(&mut self, cache_factory: Option<CacheFactory>) {
        self.cache_factory = cache_factory;
    }

    /// `dump($type, $path, $generateContent)`: writes what
    /// `generate_content` gives to `path`, unless the file exists.
    ///
    /// # Errors
    ///
    /// What `generate_content` fails with; Filesystem's `IOException`
    /// when the directory or the file cannot be written.
    pub fn dump(
        &self,
        #[cfg_attr(
            not(feature = "config"),
            expect(unused_variables, reason = "read by the config cache")
        )]
        r#type: &Type,
        path: &[u8],
        generate_content: impl FnOnce() -> Result<String>,
    ) -> Result<()> {
        #[cfg(feature = "config")]
        if let Some(cache_factory) = &self.cache_factory {
            let mut generate_content = Some(generate_content);
            let mut failure = None;
            let result = cache_factory.cache(path, &mut |cache| {
                let Some(generate_content) = generate_content.take() else {
                    return Ok(());
                };
                let resources = match self.resources(r#type) {
                    Ok(resources) => resources,
                    Err(error) => {
                        failure = Some(error);
                        return Ok(());
                    }
                };
                match generate_content() {
                    Ok(content) => cache.write(content.as_bytes(), Some(&resources)),
                    Err(error) => {
                        failure = Some(error);
                        Ok(())
                    }
                }
            });
            if let Some(error) = failure {
                return Err(error);
            }
            return result.map(drop).map_err(|e| config_error(&e));
        }
        let dir = php2rs_compatibility_tools::value::path::to_path(&self.cache_dir)
            .ok_or_else(|| io_error(&self.cache_dir, &std::io::Error::other("invalid path")))?;
        if !dir.exists() {
            std::fs::create_dir_all(&dir).map_err(|e| io_error(&self.cache_dir, &e))?;
        }
        let file = php2rs_compatibility_tools::value::path::to_path(path)
            .ok_or_else(|| io_error(path, &std::io::Error::other("invalid path")))?;
        if !file.exists() {
            let content = generate_content()?;
            std::fs::write(&file, content).map_err(|e| io_error(path, &e))?;
        }
        Ok(())
    }

    /// `new ReflectionClassResource(new \ReflectionClass($c))` for each
    /// of the type's resource classes.
    #[cfg(feature = "config")]
    fn resources(
        &self,
        r#type: &Type,
    ) -> Result<Vec<Arc<dyn symfony_config::resource::ResourceInterface>>> {
        use symfony_config::resource::reflection_class_resource::ReflectionClassResource;

        let mut class_names = Vec::new();
        self.resource_class_names(r#type, &mut class_names, &Context::new(r#type.clone()))?;
        Ok(class_names
            .iter()
            .map(|class| {
                Arc::new(ReflectionClassResource::new(&reflected_class(class), &[]))
                    as Arc<dyn symfony_config::resource::ResourceInterface>
            })
            .collect())
    }

    /// `getResourceClassNames($type, $classNames, $context)`: the classes
    /// of the object types in `type`, of their properties' types and of
    /// generic types' variable types, each once, in the order met.
    #[cfg(feature = "config")]
    fn resource_class_names(
        &self,
        r#type: &Type,
        class_names: &mut Vec<String>,
        context: &Context,
    ) -> Result<()> {
        use symfony_type_info::ty::Traversal;

        // streamers iterate collections, they never read the properties of a
        // collection class
        let collection = match r#type {
            Type::Collection(collection) => Some(collection),
            Type::ArrayShape(shape) => Some(shape.as_collection()),
            _ => None,
        };
        if let Some(collection) = collection {
            self.resource_class_names(&collection.get_collection_key_type(), class_names, context)?;
            return self.resource_class_names(
                &collection.get_collection_value_type(),
                class_names,
                context,
            );
        }
        // `$type instanceof ObjectType`: enum types are object types.
        if r#type.is_object_type()
            && let Some(class_name) = r#type.get_class_name()
            && !class_names.iter().any(|c| c == class_name)
        {
            class_names.push(class_name.to_owned());
            let properties = self.property_metadata_loader.load(
                class_name,
                &php2rs_compatibility_tools::value::PhpArray::new(),
                context,
            )?;
            for (_, property) in properties.iter() {
                self.resource_class_names(property.get_type(), class_names, context)?;
            }
        }
        if let Type::Generic(generic) = r#type {
            for variable_type in generic.get_variable_types() {
                self.resource_class_names(variable_type, class_names, context)?;
            }
        }
        // the first type is the type itself
        for t in r#type.traverse(Traversal::All).into_iter().skip(1) {
            self.resource_class_names(&t, class_names, context)?;
        }
        Ok(())
    }
}

/// The `\ReflectionClass` of `class` as the class table declares it: the
/// files of its interfaces, then of the class, its traits and its parents
/// (`loadFiles()`), and no signature hash (fixed at build time).
#[cfg(feature = "config")]
fn reflected_class(
    class: &str,
) -> symfony_config::resource::reflection_class_resource::ReflectedClass {
    use symfony_type_info::class_table;

    let mut files: Vec<Vec<u8>> = Vec::new();
    let mut push = |name: &str| {
        if let Some(entry) = class_table::get(name)
            && let Some(file) = &entry.source.file_name
        {
            files.push(file.as_bytes().to_vec());
        }
    };
    if let Some(entry) = class_table::get(class) {
        for interface in &entry.info.interfaces {
            push(interface);
        }
        let mut current = Some(entry);
        while let Some(entry) = current {
            push(&entry.info.name);
            for used in &entry.source.traits {
                push(used);
            }
            current = entry.info.parent().and_then(class_table::get);
        }
    }
    symfony_config::resource::reflection_class_resource::ReflectedClass {
        name: class.to_owned(),
        files,
        hash: String::new(),
    }
}

/// The default directory of the generated files:
/// `sys_get_temp_dir().'/json_streamer_'.hash('xxh128', __DIR__).'/read'`
/// (or `/write`). It is specific to the installation: upstream's is where
/// the package is, here it is where the program is.
pub(crate) fn default_dir(name: &str) -> Vec<u8> {
    let installation = std::env::current_exe()
        .ok()
        .and_then(|program| {
            program
                .parent()
                .map(php2rs_compatibility_tools::value::path::from_path)
        })
        .unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").as_bytes().to_vec());
    let mut dir = php2rs_compatibility_tools::value::path::from_path(&std::env::temp_dir());
    dir.extend_from_slice(b"/json_streamer_");
    dir.extend_from_slice(crate::write::stream_writer_generator::xxh128(&installation).as_bytes());
    dir.push(b'/');
    dir.extend_from_slice(name.as_bytes());
    dir
}
