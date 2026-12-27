//! Port of the symfony/asset-mapper component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

mod asset_mapper;
mod asset_mapper_compiler;
#[cfg(feature = "http-kernel")]
pub mod asset_mapper_dev_server_subscriber;
mod asset_mapper_interface;
mod asset_mapper_repository;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "console")]
pub mod command;
mod compiled_asset_mapper_config_reader;
pub mod compiler;
pub mod compressor;
mod console_invocation;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
#[cfg(feature = "console")]
pub mod event;
pub mod exception;
pub mod factory;
pub mod import_map;
mod mapped_asset;
mod mapper_aware_asset_package;
pub mod path;
mod php;
pub mod service_object;

pub use asset_mapper::AssetMapper;
pub use asset_mapper_compiler::{AssetMapperCompiler, AssetMapperFactory};
pub use asset_mapper_interface::{AssetMapperInterface, Assets};
pub use asset_mapper_repository::{AssetMapperRepository, RepositoryOptions};
pub use compiled_asset_mapper_config_reader::{
    CompiledAssetMapperConfig, CompiledAssetMapperConfigReader,
};
/// A PSR-6 cache pool of symfony/cache: the decoded compiled files
/// (`cache.asset_mapper`), the dev server's map.
#[cfg(feature = "cache")]
pub type CachePool =
    std::sync::Arc<dyn psr_cache::CacheItemPoolInterface<Item = symfony_cache::CacheItem>>;

pub use exception::{Class, Error, Result};
pub use mapped_asset::{MappedAsset, MappedAssetArgs};
pub use mapper_aware_asset_package::MapperAwareAssetPackage;
