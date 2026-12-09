//! `Factory\*`: what creates [`MappedAsset`](crate::MappedAsset)s.
//!
//! Upstream: none

mod cached_mapped_asset_factory;
mod mapped_asset_factory;
mod mapped_asset_factory_interface;
mod non_caching_self_checking_resource_checker;
pub mod serialized_asset;

pub use cached_mapped_asset_factory::CachedMappedAssetFactory;
pub use mapped_asset_factory::MappedAssetFactory;
pub use mapped_asset_factory_interface::MappedAssetFactoryInterface;
pub use non_caching_self_checking_resource_checker::NonCachingSelfCheckingResourceChecker;
