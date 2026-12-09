//! Port of Symfony\Component\AssetMapper\Compressor\CompressorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/CompressorInterface.php

use crate::exception::Result;

/// `DEFAULT_EXTENSIONS`, loosely based on
/// <https://caddyserver.com/docs/caddyfile/directives/encode#match>.
pub const DEFAULT_EXTENSIONS: [&str; 18] = [
    "css", "cur", "eot", "html", "js", "json", "md", "otc", "otf", "proto", "rss", "rtf", "svg",
    "ttc", "ttf", "txt", "wasm", "xml",
];

/// `interface CompressorInterface`.
pub trait CompressorInterface: Send + Sync {
    /// `compress($path)`: writes a compressed copy beside the file.
    fn compress(&self, path: &[u8]) -> Result<()>;
}
