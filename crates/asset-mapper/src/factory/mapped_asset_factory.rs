//! Port of Symfony\Component\AssetMapper\Factory\MappedAssetFactory.php:
//! creates a [`MappedAsset`] (compiled content, digest, public path) and
//! keeps it for later calls.
//!
//! While an asset is compiled, the half-built asset is in the cache and
//! its logical path in the list of assets being created: a compiler that
//! comes back to it gets a `CircularAssetsException` that carries it.
//! The cache sits behind a lock that is never held while a compiler
//! runs, because compilers call back into the factory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Factory/MappedAssetFactory.php

use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use super::MappedAssetFactoryInterface;
use crate::asset_mapper_compiler::AssetMapperCompiler;
use crate::exception::{Class, Error, Result};
use crate::mapped_asset::{MappedAsset, MappedAssetArgs};
use crate::path::PublicAssetsPathResolverInterface;

/// `PREDIGESTED_REGEX`.
static PREDIGESTED_REGEX: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"/-([0-9a-zA-Z]{7,128}\.digested)/").ok());

/// The extension that `getPublicPath()` puts the digest in front of.
static EXTENSION_REGEX: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(br"/\.(\w+)$/").ok());

/// `PUBLIC_DIGEST_LENGTH`.
const PUBLIC_DIGEST_LENGTH: usize = 7;

#[derive(Default)]
struct State {
    /// `$assetsCache`: logical path => asset.
    assets_cache: Vec<(Vec<u8>, Arc<MappedAsset>)>,
    /// `$assetsBeingCreated`, in order.
    assets_being_created: Vec<Vec<u8>>,
}

impl State {
    fn cached(&self, logical_path: &[u8]) -> Option<Arc<MappedAsset>> {
        self.assets_cache
            .iter()
            .find(|(k, _)| k == logical_path)
            .map(|(_, a)| Arc::clone(a))
    }

    fn cache(&mut self, logical_path: &[u8], asset: Arc<MappedAsset>) {
        match self
            .assets_cache
            .iter_mut()
            .find(|(k, _)| k == logical_path)
        {
            Some(entry) => entry.1 = asset,
            None => self.assets_cache.push((logical_path.to_vec(), asset)),
        }
    }

    fn uncache(&mut self, logical_path: &[u8]) {
        self.assets_cache.retain(|(k, _)| k != logical_path);
    }
}

/// `class MappedAssetFactory`.
pub struct MappedAssetFactory {
    assets_path_resolver: Arc<dyn PublicAssetsPathResolverInterface>,
    compiler: Arc<AssetMapperCompiler>,
    vendor_dir: Vec<u8>,
    state: Mutex<State>,
}

impl fmt::Debug for MappedAssetFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MappedAssetFactory")
            .field("vendor_dir", &String::from_utf8_lossy(&self.vendor_dir))
            .finish_non_exhaustive()
    }
}

impl MappedAssetFactory {
    /// `new MappedAssetFactory($assetsPathResolver, $compiler,
    /// $vendorDir)`.
    pub fn new(
        assets_path_resolver: Arc<dyn PublicAssetsPathResolverInterface>,
        compiler: Arc<AssetMapperCompiler>,
        vendor_dir: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            assets_path_resolver,
            compiler,
            vendor_dir: vendor_dir.into(),
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn build(&self, logical_path: &[u8], source_path: &[u8]) -> Result<()> {
        if self.state().cached(logical_path).is_some() {
            return Ok(());
        }
        let is_vendor = self.is_vendor(source_path);
        let asset = Arc::new(MappedAsset::with(
            logical_path,
            MappedAssetArgs {
                source_path: Some(source_path.to_vec()),
                public_path_without_digest: Some(
                    self.assets_path_resolver.resolve_public_path(logical_path),
                ),
                is_vendor,
                ..MappedAssetArgs::default()
            },
        ));
        self.state().cache(logical_path, Arc::clone(&asset));

        let content = self.compile_content(&asset)?;
        let (digest, is_predigested) = get_digest(&asset, content.as_deref())?;
        let public_path = self.get_public_path(&asset, content.as_deref())?;
        let complete = Arc::new(MappedAsset::with(
            asset.logical_path.clone(),
            MappedAssetArgs {
                source_path: Some(asset.source_path()?.to_vec()),
                public_path_without_digest: Some(asset.public_path_without_digest()?.to_vec()),
                public_path: Some(public_path),
                content,
                digest: Some(digest),
                is_predigested: Some(is_predigested),
                is_vendor,
                dependencies: asset.dependencies(),
                file_dependencies: asset.file_dependencies(),
                java_script_imports: asset.java_script_imports(),
            },
        ));
        self.state().cache(logical_path, complete);
        Ok(())
    }

    fn compile_content(&self, asset: &MappedAsset) -> Result<Option<Vec<u8>>> {
        let source_path = asset.source_path()?;
        if !fs::is_file(source_path) {
            return Err(Error::new(
                Class::Runtime,
                [
                    b"Asset source path \"".as_slice(),
                    source_path,
                    b"\" could not be found.",
                ]
                .concat(),
            ));
        }
        if !self.compiler.supports(asset)? {
            return Ok(None);
        }
        let content = Filesystem::new().read_file(source_path)?;
        let compiled = self.compiler.compile(&content, asset)?;
        Ok((compiled != content).then_some(compiled))
    }

    fn get_public_path(&self, asset: &MappedAsset, content: Option<&[u8]>) -> Result<Vec<u8>> {
        let (digest, is_predigested) = get_digest(asset, content)?;
        if is_predigested {
            return Ok(self
                .assets_path_resolver
                .resolve_public_path(&asset.logical_path));
        }
        let encoded = php2rs_compatibility_tools::value::base64::encode(&hex2bin(&digest));
        let digest: Vec<u8> = encoded
            .bytes()
            .take(PUBLIC_DIGEST_LENGTH)
            .map(|c| match c {
                b'+' => b'-',
                b'/' => b'_',
                c => c,
            })
            .collect();
        let mut replacement = b"-".to_vec();
        replacement.extend_from_slice(&digest);
        replacement.extend_from_slice(b"$0");
        let digested_path = match EXTENSION_REGEX.as_ref() {
            Some(re) => re
                .replace(&asset.logical_path, &replacement)
                .map_err(|e| Error::new(Class::Runtime, e.0))?,
            None => asset.logical_path.clone(),
        };
        Ok(self
            .assets_path_resolver
            .resolve_public_path(&digested_path))
    }

    fn is_vendor(&self, source_path: &[u8]) -> bool {
        let source_path = fs::realpath(source_path).unwrap_or_default();
        let vendor_dir = fs::realpath(&self.vendor_dir).unwrap_or_default();
        php2rs_compatibility_tools::value::string::truthy(&source_path)
            && php2rs_compatibility_tools::value::string::truthy(&vendor_dir)
            && source_path.starts_with(&vendor_dir)
    }
}

impl MappedAssetFactoryInterface for MappedAssetFactory {
    fn create_mapped_asset(
        &self,
        logical_path: &[u8],
        source_path: &[u8],
    ) -> Result<Option<Arc<MappedAsset>>> {
        {
            let mut state = self.state();
            if state.assets_being_created.iter().any(|p| p == logical_path) {
                let chain = state.assets_being_created.join(b" -> ".as_slice());
                let message = [
                    b"Circular reference detected while creating asset for \"".as_slice(),
                    logical_path,
                    b"\": \"",
                    &chain,
                    b" -> ",
                    logical_path,
                    b"\".",
                ]
                .concat();
                let incomplete = state
                    .cached(logical_path)
                    .unwrap_or_else(|| Arc::new(MappedAsset::new(logical_path)));
                return Err(Error::circular(incomplete, message));
            }
            state.assets_being_created.push(logical_path.to_vec());
        }

        let built = self.build(logical_path, source_path);
        let mut state = self.state();
        if built.is_err() {
            // drop the half-built asset, or the next call would return it
            // as if it were complete
            state.uncache(logical_path);
        }
        state.assets_being_created.retain(|p| p != logical_path);
        built?;
        Ok(state.cached(logical_path))
    }

    fn reset(&self) {
        let mut state = self.state();
        state.assets_cache.clear();
        state.assets_being_created.clear();
    }
}

/// `getDigest($asset, $content)`: a pre-digested file's own digest, or
/// `hash('xxh128')` of the compiled content or of the file.
fn get_digest(asset: &MappedAsset, content: Option<&[u8]>) -> Result<(Vec<u8>, bool)> {
    if let Some(re) = PREDIGESTED_REGEX.as_ref()
        && let Ok(Some(groups)) = re.captures_from(&asset.logical_path, 0)
        && let Some(Some((start, end))) = groups.get(1)
    {
        return Ok((asset.logical_path[*start..*end].to_vec(), true));
    }
    if let Some(content) = content {
        return Ok((symfony_config::resource::xxh128(content), false));
    }
    let data = Filesystem::new().read_file(asset.source_path()?)?;
    Ok((symfony_config::resource::xxh128(&data), false))
}

/// `hex2bin()` of a lowercase hexadecimal digest.
fn hex2bin(hex: &[u8]) -> Vec<u8> {
    let value = |c: u8| match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 0,
    };
    hex.as_chunks::<2>()
        .0
        .iter()
        .map(|[high, low]| value(*high) << 4 | value(*low))
        .collect()
}
