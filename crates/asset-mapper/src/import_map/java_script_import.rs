//! Port of Symfony\Component\AssetMapper\ImportMap\JavaScriptImport.php: a
//! JavaScript module one asset imports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/JavaScriptImport.php

/// `new JavaScriptImport(...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public properties"
)]
pub struct JavaScriptImport {
    /// The import name: the bare module name, or the asset's public path
    /// without digest for a relative import.
    pub import_name: Vec<u8>,
    pub asset_logical_path: Vec<u8>,
    pub asset_source_path: Vec<u8>,
    /// A dynamic `import()`.
    pub is_lazy: bool,
    /// Whether the asset joins the importmap implicitly (a relative
    /// import).
    pub add_implicitly_to_import_map: bool,
}

impl JavaScriptImport {
    /// `new JavaScriptImport($importName, $assetLogicalPath,
    /// $assetSourcePath)` with the defaults (not lazy, not implicit).
    pub fn new(
        import_name: impl Into<Vec<u8>>,
        asset_logical_path: impl Into<Vec<u8>>,
        asset_source_path: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            import_name: import_name.into(),
            asset_logical_path: asset_logical_path.into(),
            asset_source_path: asset_source_path.into(),
            is_lazy: false,
            add_implicitly_to_import_map: false,
        }
    }

    /// `$isLazy`.
    #[must_use]
    pub fn lazy(mut self, is_lazy: bool) -> Self {
        self.is_lazy = is_lazy;
        self
    }

    /// `$addImplicitlyToImportMap`.
    #[must_use]
    pub fn implicit(mut self, add: bool) -> Self {
        self.add_implicitly_to_import_map = add;
        self
    }
}
