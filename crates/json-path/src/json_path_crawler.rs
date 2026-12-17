//! `JsonPathCrawler`: creates crawlers sharing custom functions.
//!
//! Upstream: symfony/json-path JsonPathCrawler.php

use std::collections::HashMap;
use std::sync::Arc;

use crate::functions::{FunctionMetadata, FunctionsProvider};
use crate::json_crawler::{JsonCrawler, Raw};
use crate::json_path_crawler_interface::JsonPathCrawlerInterface;

/// `JsonPathCrawler`.
#[derive(Clone, Default)]
pub struct JsonPathCrawler {
    functions_provider: Option<Arc<dyn FunctionsProvider>>,
    functions_metadata: HashMap<String, FunctionMetadata>,
}

impl std::fmt::Debug for JsonPathCrawler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsonPathCrawler")
            .field("functions_metadata", &self.functions_metadata)
            .finish_non_exhaustive()
    }
}

impl JsonPathCrawler {
    /// `new JsonPathCrawler($functionsProvider, $functionsMetadata)`.
    pub fn new(
        functions_provider: Option<Arc<dyn FunctionsProvider>>,
        functions_metadata: HashMap<String, FunctionMetadata>,
    ) -> Self {
        Self {
            functions_provider,
            functions_metadata,
        }
    }
}

impl JsonPathCrawlerInterface for JsonPathCrawler {
    fn crawl(&self, raw: impl Into<Raw>) -> JsonCrawler {
        JsonCrawler::with_functions(
            raw,
            self.functions_provider.clone(),
            self.functions_metadata.clone(),
        )
    }
}
