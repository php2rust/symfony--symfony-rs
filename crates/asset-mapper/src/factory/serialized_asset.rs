//! `serialize()` and `unserialize()` of a [`MappedAsset`], the content of
//! `CachedMappedAssetFactory`'s cache files: `serialize([$resources,
//! $mappedAsset])`.
//!
//! The text is PHP's: the class's declared properties in declaration
//! order (`sourcePath`, `publicPath`, `publicPathWithoutDigest`,
//! `publicExtension`, `content`, `digest`, `isPredigested`, then the
//! promoted `logicalPath`, `isVendor` and the private `dependencies`,
//! `fileDependencies`, `javaScriptImports`), an unset typed property
//! left out, a dependency met again written as PHP's back-reference
//! `r:N;`. Recorded from PHP 8.4.27 (`tests/data/serialized_assets.json`).
//! `JavaScriptImport`s are values here, so one import object added twice
//! is written twice rather than as a back-reference.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Value};
use symfony_config::resource::{
    DirectoryResource, FileExistenceResource, FileResource, ResourceInterface, directory_resource,
    file_existence_resource, file_resource,
};

use crate::exception::{Class, Error, Result};
use crate::import_map::JavaScriptImport;
use crate::{MappedAsset, MappedAssetArgs};

const MAPPED_ASSET: &str = "Symfony\\Component\\AssetMapper\\MappedAsset";
const JAVA_SCRIPT_IMPORT: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\JavaScriptImport";

/// A private property's name as PHP mangles it: `\0Class\0name`.
fn private(name: &str) -> Vec<u8> {
    [b"\0", MAPPED_ASSET.as_bytes(), b"\0", name.as_bytes()].concat()
}

fn string(bytes: &[u8]) -> Value {
    Value::from(PhpString::from(bytes.to_vec()))
}

/// `serialize($mappedAsset)`.
pub fn serialize_asset(asset: &Arc<MappedAsset>) -> Vec<u8> {
    let mut objects = HashMap::new();
    serialize(&asset_value(asset, &mut objects))
        .as_bytes()
        .to_vec()
}

/// `serialize([$resources, $mappedAsset])`.
pub fn serialize_cache(
    resources: &[Arc<dyn ResourceInterface>],
    asset: &Arc<MappedAsset>,
) -> Result<Vec<u8>> {
    let resources = resources
        .iter()
        .map(|resource| {
            Ok(Value::new_object(GenericObject::new(
                resource.class(),
                resource.serialize()?,
            )))
        })
        .collect::<Result<Vec<Value>>>()?;
    let asset = asset_value(asset, &mut HashMap::new());
    let data = PhpArray::list([Value::Array(PhpArray::list(resources)), asset]);
    Ok(serialize(&Value::Array(data)).as_bytes().to_vec())
}

/// The asset as a PHP object; an asset met before is the same object, so
/// that `serialize()` writes a back-reference.
fn asset_value(asset: &Arc<MappedAsset>, objects: &mut HashMap<usize, Object>) -> Value {
    let address = Arc::as_ptr(asset) as usize;
    if let Some(object) = objects.get(&address) {
        return Value::Object(Arc::clone(object));
    }

    let mut properties = PhpArray::new();
    let mut set = |name: &[u8], value: Value| properties.insert(Key::Str(name.into()), value);
    if let Ok(source_path) = asset.source_path() {
        set(b"sourcePath", string(source_path));
    }
    if let Ok(public_path) = asset.public_path() {
        set(b"publicPath", string(public_path));
    }
    if let Ok(path) = asset.public_path_without_digest() {
        set(b"publicPathWithoutDigest", string(path));
    }
    if let Ok(extension) = asset.public_extension() {
        set(b"publicExtension", string(extension));
    }
    set(
        b"content",
        asset.content.as_deref().map_or(Value::Null, string),
    );
    if let Ok(digest) = asset.digest() {
        set(b"digest", string(digest));
    }
    if let Ok(is_predigested) = asset.is_predigested() {
        set(b"isPredigested", Value::Bool(is_predigested));
    }
    set(b"logicalPath", string(&asset.logical_path));
    set(b"isVendor", Value::Bool(asset.is_vendor));

    let dependencies: Vec<Value> = asset
        .dependencies()
        .iter()
        .map(|dependency| asset_value(dependency, objects))
        .collect();
    let file_dependencies = asset
        .file_dependencies()
        .iter()
        .map(|path| string(path))
        .collect::<Vec<_>>();
    let imports = asset
        .java_script_imports()
        .iter()
        .map(import_value)
        .collect::<Vec<_>>();
    properties.insert(
        Key::Str(private("dependencies").into()),
        Value::Array(PhpArray::list(dependencies)),
    );
    properties.insert(
        Key::Str(private("fileDependencies").into()),
        Value::Array(PhpArray::list(file_dependencies)),
    );
    properties.insert(
        Key::Str(private("javaScriptImports").into()),
        Value::Array(PhpArray::list(imports)),
    );

    // The object is registered once it is complete: a dependency cannot
    // be the asset itself (the factory refuses circular assets).
    let object: Object = Arc::new(GenericObject::new(MAPPED_ASSET, properties));
    objects.insert(address, Arc::clone(&object));
    Value::Object(object)
}

fn import_value(import: &JavaScriptImport) -> Value {
    let mut properties = PhpArray::new();
    let mut set = |name: &[u8], value: Value| properties.insert(Key::Str(name.into()), value);
    set(b"importName", string(&import.import_name));
    set(b"assetLogicalPath", string(&import.asset_logical_path));
    set(b"assetSourcePath", string(&import.asset_source_path));
    set(b"isLazy", Value::Bool(import.is_lazy));
    set(
        b"addImplicitlyToImportMap",
        Value::Bool(import.add_implicitly_to_import_map),
    );
    Value::new_object(GenericObject::new(JAVA_SCRIPT_IMPORT, properties))
}

/// `unserialize($data, ['allowed_classes' => true])`, for data that must
/// be a `MappedAsset`. Data that is not one is refused: PHP's
/// `CachedMappedAssetFactory` would hand it on as the asset (or `false`).
pub fn unserialize_asset(data: &[u8], cache_path: &[u8]) -> Result<Arc<MappedAsset>> {
    let mut classes = Classes::new();
    classes.allow(MAPPED_ASSET).allow(JAVA_SCRIPT_IMPORT);
    let value = unserialize(data, &classes, &Registry::default());
    let mut assets = HashMap::new();
    match value {
        Some(Value::Object(object)) => restore_asset(&object, &mut assets, cache_path),
        _ => Err(refused(cache_path)),
    }
}

/// `[$resources, $mappedAsset]`: what a cache file holds.
pub type CachedAsset = (Vec<Arc<dyn ResourceInterface>>, Arc<MappedAsset>);

/// `[$resources, $mappedAsset] = unserialize($data, ['allowed_classes' =>
/// true])`, for data that must be a cache file's; other data is refused.
pub fn unserialize_cache(data: &[u8], cache_path: &[u8]) -> Result<CachedAsset> {
    let mut classes = Classes::new();
    classes
        .allow(MAPPED_ASSET)
        .allow(JAVA_SCRIPT_IMPORT)
        .allow(file_resource::CLASS)
        .allow(directory_resource::CLASS)
        .allow(file_existence_resource::CLASS);
    let Some(Value::Array(data)) = unserialize(data, &classes, &Registry::default()) else {
        return Err(refused(cache_path));
    };
    let (Some(Value::Array(resources)), Some(Value::Object(asset))) =
        (data.get(&Key::Int(0)), data.get(&Key::Int(1)))
    else {
        return Err(refused(cache_path));
    };
    let resources = resources
        .values()
        .map(|resource| match resource {
            Value::Object(resource) => restore_resource(resource, cache_path),
            _ => Err(refused(cache_path)),
        })
        .collect::<Result<Vec<_>>>()?;
    let asset = restore_asset(asset, &mut HashMap::new(), cache_path)?;
    Ok((resources, asset))
}

fn restore_resource(object: &Object, cache_path: &[u8]) -> Result<Arc<dyn ResourceInterface>> {
    let class = object.class();
    let data = object.properties();
    Ok(if class.eq_ignore_ascii_case(file_resource::CLASS) {
        Arc::new(FileResource::from_serialized(&data)?)
    } else if class.eq_ignore_ascii_case(directory_resource::CLASS) {
        Arc::new(DirectoryResource::from_serialized(&data)?)
    } else if class.eq_ignore_ascii_case(file_existence_resource::CLASS) {
        Arc::new(FileExistenceResource::from_serialized(&data)?)
    } else {
        return Err(refused(cache_path));
    })
}

fn refused(cache_path: &[u8]) -> Error {
    Error::new(
        Class::Unsupported,
        format!(
            "The cache file \"{}\" does not hold a serialized MappedAsset",
            String::from_utf8_lossy(cache_path)
        ),
    )
}

fn restore_asset(
    object: &Object,
    assets: &mut HashMap<usize, Option<Arc<MappedAsset>>>,
    cache_path: &[u8],
) -> Result<Arc<MappedAsset>> {
    if !object.class().eq_ignore_ascii_case(MAPPED_ASSET) {
        return Err(refused(cache_path));
    }
    let address = Arc::as_ptr(object).cast::<()>() as usize;
    match assets.get(&address) {
        Some(Some(asset)) => return Ok(Arc::clone(asset)),
        // an asset that depends on itself
        Some(None) => return Err(refused(cache_path)),
        None => {}
    }
    assets.insert(address, None);

    let properties = object.properties();
    let get = |name: &[u8]| properties.get(&Key::Str(name.into()));
    let text = |name: &[u8]| -> Result<Option<Vec<u8>>> {
        match get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.as_bytes().to_vec())),
            Some(_) => Err(refused(cache_path)),
        }
    };
    let flag = |name: &[u8]| -> Result<Option<bool>> {
        match get(name) {
            None => Ok(None),
            Some(Value::Bool(flag)) => Ok(Some(*flag)),
            Some(_) => Err(refused(cache_path)),
        }
    };
    let list = |name: &str| -> Result<Vec<Value>> {
        match properties.get(&Key::Str(private(name).into())) {
            None => Ok(Vec::new()),
            Some(Value::Array(items)) => Ok(items.values().cloned().collect()),
            Some(_) => Err(refused(cache_path)),
        }
    };

    let Some(logical_path) = text(b"logicalPath")? else {
        return Err(refused(cache_path));
    };
    let content = match get(b"content") {
        None | Some(Value::Null) => None,
        Some(Value::String(content)) => Some(content.as_bytes().to_vec()),
        Some(_) => return Err(refused(cache_path)),
    };
    let mut dependencies = Vec::new();
    for dependency in list("dependencies")? {
        let Value::Object(dependency) = dependency else {
            return Err(refused(cache_path));
        };
        dependencies.push(restore_asset(&dependency, assets, cache_path)?);
    }
    let mut file_dependencies = Vec::new();
    for path in list("fileDependencies")? {
        let Value::String(path) = path else {
            return Err(refused(cache_path));
        };
        file_dependencies.push(path.as_bytes().to_vec());
    }
    let mut java_script_imports = Vec::new();
    for import in list("javaScriptImports")? {
        let Value::Object(import) = import else {
            return Err(refused(cache_path));
        };
        java_script_imports.push(restore_import(&import, cache_path)?);
    }

    let asset = Arc::new(MappedAsset::restore(
        logical_path,
        MappedAssetArgs {
            source_path: text(b"sourcePath")?,
            public_path_without_digest: text(b"publicPathWithoutDigest")?,
            public_path: text(b"publicPath")?,
            content,
            digest: text(b"digest")?,
            is_predigested: flag(b"isPredigested")?,
            is_vendor: flag(b"isVendor")?.unwrap_or(false),
            dependencies,
            file_dependencies,
            java_script_imports,
        },
        text(b"publicExtension")?,
    ));
    assets.insert(address, Some(Arc::clone(&asset)));
    Ok(asset)
}

fn restore_import(object: &Object, cache_path: &[u8]) -> Result<JavaScriptImport> {
    if !object.class().eq_ignore_ascii_case(JAVA_SCRIPT_IMPORT) {
        return Err(refused(cache_path));
    }
    let properties = object.properties();
    let text = |name: &[u8]| match properties.get(&Key::Str(name.into())) {
        Some(Value::String(text)) => Ok(text.as_bytes().to_vec()),
        _ => Err(refused(cache_path)),
    };
    let flag = |name: &[u8]| match properties.get(&Key::Str(name.into())) {
        Some(Value::Bool(flag)) => Ok(*flag),
        _ => Err(refused(cache_path)),
    };
    Ok(JavaScriptImport::new(
        text(b"importName")?,
        text(b"assetLogicalPath")?,
        text(b"assetSourcePath")?,
    )
    .lazy(flag(b"isLazy")?)
    .implicit(flag(b"addImplicitlyToImportMap")?))
}
