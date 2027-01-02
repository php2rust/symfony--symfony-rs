//! Port of Symfony\Component\HttpKernel\HttpCache\Ssi.php: the SSI
//! capabilities.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/Ssi.php

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_foundation::request_stack::RequestHandle;

use super::abstract_surrogate::{
    AbstractSurrogate, foundation, mask_cdata_sections, pcre, split_capture, tag_options, unmask,
};
use super::esi::content_type;
use super::response_cache_strategy::ResponseCacheStrategy;
use super::response_cache_strategy_interface::ResponseCacheStrategyInterface;
use super::surrogate_interface::{SurrogateCache, SurrogateInterface};
use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// `Ssi`.
#[derive(Debug, Default)]
pub struct Ssi(pub AbstractSurrogate);

impl Ssi {
    /// `new Ssi()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new Ssi($contentTypes)`.
    pub const fn with_content_types(content_types: Vec<PhpString>) -> Self {
        Self(AbstractSurrogate::new(content_types))
    }
}

impl SurrogateInterface for Ssi {
    fn get_name(&self) -> &'static str {
        "ssi"
    }

    fn create_cache_strategy(&self) -> Box<dyn ResponseCacheStrategyInterface> {
        Box::new(ResponseCacheStrategy::new())
    }

    fn has_surrogate_capability(&self, request: &RequestHandle) -> bool {
        AbstractSurrogate::has_surrogate_capability(self.get_name(), request)
    }

    fn add_surrogate_capability(&self, request: &RequestHandle) -> Result<(), Throwable> {
        AbstractSurrogate::add_surrogate_capability(self.get_name(), request)
    }

    fn add_surrogate_control(&self, response: &ResponseHandle) -> Result<(), Throwable> {
        let has_tag = response.with(|r| {
            r.get_content()
                .is_some_and(|c| c.as_bytes().windows(12).any(|w| w == b"<!--#include"))
        });
        if has_tag {
            response.with_mut(|r| {
                r.headers_mut()
                    .set(b"Surrogate-Control", "content=\"SSI/1.0\"", true)
                    .map_err(foundation)
            })?;
        }
        Ok(())
    }

    fn needs_parsing(&self, response: &ResponseHandle) -> Result<bool, Throwable> {
        AbstractSurrogate::needs_parsing(self.get_name(), response)
    }

    fn render_include_tag(
        &self,
        uri: &[u8],
        _alt: Option<&[u8]>,
        _ignore_errors: bool,
        _comment: &[u8],
    ) -> PhpString {
        let mut tag = b"<!--#include virtual=\"".to_vec();
        tag.extend_from_slice(uri);
        tag.extend_from_slice(b"\" -->");
        PhpString::from(tag)
    }

    fn process(
        &self,
        _request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<ResponseHandle, Throwable> {
        let content_type = content_type(response);
        if !self
            .0
            .content_types
            .iter()
            .any(|t| t.as_bytes() == content_type)
        {
            return Ok(response.clone());
        }

        // we don't use a proper XML parser here as we can have SSI tags in a plain text response
        let content = response.with(|r| r.get_content().cloned().unwrap_or_default());
        let (content, sections) = mask_cdata_sections(content.as_bytes(), false)?;
        let boundary = AbstractSurrogate::generate_body_eval_boundary()?;
        let mut chunks = split_capture(&pcre(r"#(<!--\#include\s+(.*?)\s*-->)#")?, &content)?;

        let options_pattern = pcre(r#"/(virtual)="([^"]*?)"/"#)?;
        let mut i = 1;
        while i + 1 < chunks.len() {
            let options = tag_options(&options_pattern, &chunks[i + 1])?;
            // a tag without a readable "virtual" attribute, like one printed in a JSON string, is left as is
            if let Some((_, virtual_uri)) = options.into_iter().find(|(n, _)| n == b"virtual") {
                let mut chunk = boundary.as_bytes().to_vec();
                chunk.extend_from_slice(&virtual_uri);
                chunk.extend_from_slice(b"\n\n\n");
                chunks[i] = chunk;
            }
            chunks[i + 1].clear();
            i += 3;
        }
        let mut content = boundary.as_bytes().to_vec();
        content.extend_from_slice(&unmask(&chunks.concat(), &sections));
        content.extend_from_slice(boundary.as_bytes());

        response.with_mut(|r| -> Result<(), Throwable> {
            r.set_content(Some(PhpString::from(content)))
                .map_err(foundation)?;
            r.headers_mut()
                .set(b"X-Body-Eval", "SSI", true)
                .map_err(foundation)
        })?;

        // remove SSI/1.0 from the Surrogate-Control header
        AbstractSurrogate::remove_from_control(self.get_name(), response)?;

        Ok(response.clone())
    }

    fn handle(
        &self,
        cache: &dyn SurrogateCache,
        uri: &[u8],
        alt: &[u8],
        ignore_errors: bool,
    ) -> Result<PhpString, Throwable> {
        self.0.handle(cache, uri, alt, ignore_errors)
    }
}
