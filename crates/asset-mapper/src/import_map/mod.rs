//! `ImportMap\*`: the importmap's configuration and the JavaScript
//! imports assets declare.
//!
//! Upstream: none

mod batch_http_client;
mod import_map_auditor;
mod import_map_config_reader;
mod import_map_entries;
mod import_map_entry;
mod import_map_generator;
mod import_map_manager;
mod import_map_package_audit;
mod import_map_renderer;
mod import_map_type;
mod import_map_update_checker;
mod import_map_version_checker;
mod java_script_import;
mod package_require_options;
mod package_update_info;
mod package_version_problem;
mod remote_package_downloader;
mod remote_package_storage;
pub mod resolver;

pub use import_map_auditor::ImportMapAuditor;
pub use import_map_config_reader::{ImportMapConfig, ImportMapConfigReader};
pub use import_map_entries::ImportMapEntries;
pub use import_map_entry::ImportMapEntry;
pub use import_map_generator::{
    ENTRIES_ALL, ENTRIES_REACHABLE, IMPORT_MAP_CACHE_FILENAME, ImportMapGenerator,
    entrypoint_cache_filename, entrypoint_reachable_cache_filename,
};
pub use import_map_manager::{ImportMapManager, ImportMapPackageManager, ParsedPackageName};
pub use import_map_package_audit::{ImportMapPackageAudit, ImportMapPackageAuditVulnerability};
pub use import_map_renderer::{ImportMapData, ImportMapRenderer};
pub use import_map_type::ImportMapType;
pub use import_map_update_checker::{ImportMapUpdateChecker, UpdateChecker};
pub use import_map_version_checker::{ImportMapVersionChecker, VersionChecker, compare_versions};
pub use java_script_import::JavaScriptImport;
pub use package_require_options::PackageRequireOptions;
pub use package_update_info::PackageUpdateInfo;
pub use package_version_problem::PackageVersionProblem;
pub use remote_package_downloader::{PackageDownloader, RemotePackageDownloader};
pub use remote_package_storage::{RemotePackageStorage, RemotePackageStore};
/// What `include` of a data file returns (moved to symfony-var-exporter,
/// which symfony-cache's `PhpArrayAdapter` also reads with).
pub use symfony_var_exporter::php_file;
