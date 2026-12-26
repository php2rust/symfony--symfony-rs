//! `Factory\*`: what creates [`MappedAsset`](crate::MappedAsset)s.
//!
//! Upstream: none

mod cached_mapped_asset_factory;
mod mapped_asset_factory;
mod mapped_asset_factory_interface;
pub mod serialized_asset;

pub use cached_mapped_asset_factory::CachedMappedAssetFactory;
pub use mapped_asset_factory::MappedAssetFactory;
pub use mapped_asset_factory_interface::MappedAssetFactoryInterface;
