//! The asset compilers (`Compiler\*`).
//!
//! Upstream: none

mod asset_compiler_interface;
mod css_asset_url_compiler;
mod java_script_import_path_compiler;
pub mod parser;
mod source_mapping_urls_compiler;

use std::sync::Arc;

pub use asset_compiler_interface::{AssetCompilerInterface, MissingImportMode};
pub use css_asset_url_compiler::CssAssetUrlCompiler;
pub(crate) use css_asset_url_compiler::{ASSET_URL_PATTERN, asset_url};
pub use java_script_import_path_compiler::JavaScriptImportPathCompiler;
use psr_log::LoggerInterface;
pub use source_mapping_urls_compiler::SourceMappingUrlsCompiler;

use crate::exception::{Class, Error, Result};

/// `handleMissingImport($message, $e)`, which the CSS and JavaScript
/// compilers share.
pub(crate) fn handle_missing_import(
    mode: MissingImportMode,
    logger: Option<&Arc<dyn LoggerInterface>>,
    message: Vec<u8>,
    previous: Option<Error>,
) -> Result<()> {
    match mode {
        MissingImportMode::Ignore => Ok(()),
        MissingImportMode::Warn => {
            if let Some(logger) = logger {
                logger.warning(&String::from_utf8_lossy(&message), Vec::new());
            }
            Ok(())
        }
        MissingImportMode::Strict => {
            Err(Error::new(Class::Runtime, message).with_previous(previous))
        }
    }
}
