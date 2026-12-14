//! Upstream: none
//!
//! The transform data: CLDR's rules as ICU4X compiled them
//! (`data/transforms.jsonl`, served as JSON buffers) and the ICU ids of
//! each transform (`data/ids.tsv`). scripts/icu-data.sh writes both.

use std::collections::HashMap;
use std::sync::LazyLock;

use icu_experimental::transliterate::provider::TransliteratorRulesV1;
use icu_provider::buf::BufferFormat;
use icu_provider::prelude::*;

/// The compiled rules by BCP 47 id.
static RULES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    include_str!("../data/transforms.jsonl")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

/// The BCP 47 id of each lowercase ICU id that ICU can create (visibility
/// "external").
static IDS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    include_str!("../data/ids.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (name, bcp47, visibility) = (fields.next()?, fields.next()?, fields.next()?);
            (visibility == "external").then_some((name, bcp47))
        })
        .collect()
});

/// The BCP 47 id of the transform with this ICU id (any case), if any.
pub(crate) fn bcp47_of(id: &str) -> Option<&'static str> {
    IDS.get(id.to_ascii_lowercase().as_str()).copied()
}

/// Whether some transform has this target (any case) and no variant: ICU
/// registers `Any-<target>` for the script targets of its transforms.
pub(crate) fn has_target(target: &str) -> bool {
    let suffix = format!("-{}", target.to_ascii_lowercase());
    IDS.keys().any(|id| id.ends_with(&suffix))
}

/// The compiled rules as a buffer provider: the JSON of each transform.
#[derive(Debug)]
pub(crate) struct Rules;

impl DynamicDataProvider<BufferMarker> for Rules {
    fn load_data(
        &self,
        marker: DataMarkerInfo,
        req: DataRequest,
    ) -> Result<DataResponse<BufferMarker>, DataError> {
        if marker.id != TransliteratorRulesV1::INFO.id {
            return Err(DataErrorKind::MarkerNotFound.with_req(marker, req));
        }
        let json = RULES
            .get(req.id.marker_attributes.as_str())
            .ok_or_else(|| DataErrorKind::IdentifierNotFound.with_req(marker, req))?;
        let mut metadata = DataResponseMetadata::default();
        metadata.buffer_format = Some(BufferFormat::Json);
        Ok(DataResponse {
            metadata,
            payload: DataPayload::from_static_buffer(json.as_bytes()),
        })
    }
}
