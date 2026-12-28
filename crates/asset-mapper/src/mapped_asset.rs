//! Port of Symfony\Component\AssetMapper\MappedAsset.php: an asset the
//! mapper knows, with its paths, compiled content, digest and what it
//! depends on.
//!
//! Upstream's readonly properties that the constructor may leave unset
//! (`sourcePath`, `publicPath`, `publicPathWithoutDigest`,
//! `publicExtension`, `digest`, `isPredigested`) are `Option`s here; their
//! accessors give PHP's `\Error` for a read before initialization. The
//! named constructor arguments are the fields of [`MappedAssetArgs`].
//! Dependencies, file dependencies and JavaScript imports are added while
//! the asset is compiled, through a shared reference (the factory hands
//! the half-built asset to compilers and, on a circular reference, to
//! other assets), so they sit behind locks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper MappedAsset.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::exception::{Class, Error, Result};
use crate::import_map::JavaScriptImport;

const CLASS: &str = "Symfony\\Component\\AssetMapper\\MappedAsset";

/// The constructor's optional arguments, by name.
#[derive(Debug, Clone, Default)]
pub struct MappedAssetArgs {
    pub source_path: Option<Vec<u8>>,
    pub public_path_without_digest: Option<Vec<u8>>,
    pub public_path: Option<Vec<u8>>,
    pub content: Option<Vec<u8>>,
    pub digest: Option<Vec<u8>>,
    pub is_predigested: Option<bool>,
    pub is_vendor: bool,
    pub dependencies: Vec<Arc<MappedAsset>>,
    pub file_dependencies: Vec<Vec<u8>>,
    pub java_script_imports: Vec<JavaScriptImport>,
}

/// `final class MappedAsset`.
#[derive(Debug)]
pub struct MappedAsset {
    /// The path in the asset mapper, e.g. `images/foo.png`.
    pub logical_path: Vec<u8>,
    source_path: Option<Vec<u8>>,
    public_path: Option<Vec<u8>>,
    public_path_without_digest: Option<Vec<u8>>,
    public_extension: Option<Vec<u8>>,
    /// The compiled content, or `None` when it equals the source file's.
    pub content: Option<Vec<u8>>,
    digest: Option<Vec<u8>>,
    is_predigested: Option<bool>,
    /// Whether the source is under the vendor directory.
    pub is_vendor: bool,
    dependencies: Mutex<Vec<Arc<Self>>>,
    file_dependencies: Mutex<Vec<Vec<u8>>>,
    java_script_imports: Mutex<Vec<JavaScriptImport>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn uninitialized(property: &str) -> Error {
    Error::new(
        Class::PhpError,
        format!("Typed property {CLASS}::${property} must not be accessed before initialization"),
    )
}

impl Clone for MappedAsset {
    fn clone(&self) -> Self {
        Self {
            logical_path: self.logical_path.clone(),
            source_path: self.source_path.clone(),
            public_path: self.public_path.clone(),
            public_path_without_digest: self.public_path_without_digest.clone(),
            public_extension: self.public_extension.clone(),
            content: self.content.clone(),
            digest: self.digest.clone(),
            is_predigested: self.is_predigested,
            is_vendor: self.is_vendor,
            dependencies: Mutex::new(self.dependencies()),
            file_dependencies: Mutex::new(self.file_dependencies()),
            java_script_imports: Mutex::new(self.java_script_imports()),
        }
    }
}

impl MappedAsset {
    /// `new MappedAsset($logicalPath)`.
    pub fn new(logical_path: impl Into<Vec<u8>>) -> Self {
        Self::with(logical_path, MappedAssetArgs::default())
    }

    /// `new MappedAsset($logicalPath, ...$args)`.
    pub fn with(logical_path: impl Into<Vec<u8>>, args: MappedAssetArgs) -> Self {
        let public_extension = args
            .public_path_without_digest
            .as_deref()
            .map(|p| php2rs_compatibility_tools::value::path::pathinfo_extension(p).to_vec());
        Self {
            logical_path: logical_path.into(),
            source_path: args.source_path,
            public_path: args.public_path,
            public_path_without_digest: args.public_path_without_digest,
            public_extension,
            content: args.content,
            digest: args.digest,
            is_predigested: args.is_predigested,
            is_vendor: args.is_vendor,
            dependencies: Mutex::new(args.dependencies),
            file_dependencies: Mutex::new(args.file_dependencies),
            java_script_imports: Mutex::new(args.java_script_imports),
        }
    }

    /// An asset as `unserialize()` restores it: every property as it was
    /// written, `publicExtension` included.
    pub(crate) fn restore(
        logical_path: Vec<u8>,
        args: MappedAssetArgs,
        public_extension: Option<Vec<u8>>,
    ) -> Self {
        Self {
            public_extension,
            ..Self::with(logical_path, args)
        }
    }

    /// `$sourcePath`: the file on disk.
    pub fn source_path(&self) -> Result<&[u8]> {
        self.source_path
            .as_deref()
            .ok_or_else(|| uninitialized("sourcePath"))
    }

    /// `$publicPath`: the public path, with the digest.
    pub fn public_path(&self) -> Result<&[u8]> {
        self.public_path
            .as_deref()
            .ok_or_else(|| uninitialized("publicPath"))
    }

    /// `$publicPathWithoutDigest`.
    pub fn public_path_without_digest(&self) -> Result<&[u8]> {
        self.public_path_without_digest
            .as_deref()
            .ok_or_else(|| uninitialized("publicPathWithoutDigest"))
    }

    /// `$publicExtension`: the public path's extension (`pathinfo()`).
    pub fn public_extension(&self) -> Result<&[u8]> {
        self.public_extension
            .as_deref()
            .ok_or_else(|| uninitialized("publicExtension"))
    }

    /// `$digest`.
    pub fn digest(&self) -> Result<&[u8]> {
        self.digest
            .as_deref()
            .ok_or_else(|| uninitialized("digest"))
    }

    /// `$isPredigested`.
    pub fn is_predigested(&self) -> Result<bool> {
        self.is_predigested
            .ok_or_else(|| uninitialized("isPredigested"))
    }

    /// Whether `$publicExtension` is set and equals `extension` (what
    /// the compilers' `supports()` read).
    pub fn has_public_extension(&self, extension: &[u8]) -> bool {
        self.public_extension.as_deref() == Some(extension)
    }

    /// `getDependencies()`.
    pub fn dependencies(&self) -> Vec<Arc<Self>> {
        lock(&self.dependencies).clone()
    }

    /// `addDependency($asset)`.
    pub fn add_dependency(&self, asset: Arc<Self>) {
        lock(&self.dependencies).push(asset);
    }

    /// `getFileDependencies()`.
    pub fn file_dependencies(&self) -> Vec<Vec<u8>> {
        lock(&self.file_dependencies).clone()
    }

    /// `addFileDependency($sourcePath)`.
    pub fn add_file_dependency(&self, source_path: impl Into<Vec<u8>>) {
        lock(&self.file_dependencies).push(source_path.into());
    }

    /// `getJavaScriptImports()`.
    pub fn java_script_imports(&self) -> Vec<JavaScriptImport> {
        lock(&self.java_script_imports).clone()
    }

    /// `addJavaScriptImport($import)`.
    pub fn add_java_script_import(&self, import: JavaScriptImport) {
        lock(&self.java_script_imports).push(import);
    }
}
