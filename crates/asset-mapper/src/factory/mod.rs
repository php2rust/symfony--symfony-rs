//! `Factory\*`: what creates [`MappedAsset`](crate::MappedAsset)s.
//!
//! Upstream: none

mod mapped_asset_factory;
mod mapped_asset_factory_interface;

pub use mapped_asset_factory::MappedAssetFactory;
pub use mapped_asset_factory_interface::MappedAssetFactoryInterface;
