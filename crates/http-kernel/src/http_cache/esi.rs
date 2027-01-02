//! Port of Symfony\Component\HttpKernel\HttpCache\Esi.php: the ESI
//! capabilities (ESI Language Specification 1.0, Edge Architecture
//! Specification).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/Esi.php

use php2rs_compatibility_tools::value::PhpString;
use symfony_http_foundation::request_stack::RequestHandle;

use super::abstract_surrogate::{
    AbstractSurrogate, foundation, mask_cdata_sections, match_error, pcre, split_capture,
    tag_options, unmask,
};
use super::response_cache_strategy::ResponseCacheStrategy;
use super::response_cache_strategy_interface::ResponseCacheStrategyInterface;
use super::surrogate_interface::{SurrogateCache, SurrogateInterface};
use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// `Esi`.
#[derive(Debug, Default)]
pub struct Esi(pub AbstractSurrogate);

impl Esi {
    /// `new Esi()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new Esi($contentTypes)`.
    pub const fn with_content_types(content_types: Vec<PhpString>) -> Self {
        Self(AbstractSurrogate::new(content_types))
    }
}

/// The content type before any `;`, `text/html` when there is none.
pub(crate) fn content_type(response: &ResponseHandle) -> Vec<u8> {
    let content_type = response
        .with(|r| r.headers().get("Content-Type", None))
        .filter(|t| !t.is_empty() && t.as_bytes() != b"0")
        .unwrap_or_else(|| PhpString::from("text/html"));
    content_type
        .as_bytes()
        .split(|&c| c == b';')
        .next()
        .unwrap_or_default()
        .to_vec()
}

impl SurrogateInterface for Esi {
    fn get_name(&self) -> &'static str {
        "esi"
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
                .is_some_and(|c| c.as_bytes().windows(12).any(|w| w == b"<esi:include"))
        });
        if has_tag {
            response.with_mut(|r| {
                r.headers_mut()
                    .set(b"Surrogate-Control", "content=\"ESI/1.0\"", true)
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
        alt: Option<&[u8]>,
        ignore_errors: bool,
        comment: &[u8],
    ) -> PhpString {
        let mut html = b"<esi:include src=\"".to_vec();
        html.extend_from_slice(uri);
        html.push(b'"');
        if ignore_errors {
            html.extend_from_slice(b" onerror=\"continue\"");
        }
        if let Some(alt) = alt.filter(|a| !a.is_empty() && *a != b"0") {
            html.extend_from_slice(b" alt=\"");
            html.extend_from_slice(alt);
            html.push(b'"');
        }
        html.extend_from_slice(b" />");

        if !comment.is_empty() && comment != b"0" {
            let mut tagged = b"<esi:comment text=\"".to_vec();
            tagged.extend_from_slice(comment);
            tagged.extend_from_slice(b"\" />\n");
            tagged.extend_from_slice(&html);
            return PhpString::from(tagged);
        }

        PhpString::from(html)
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

        // we don't use a proper XML parser here as we can have ESI tags in a plain text response
        let content = response.with(|r| r.get_content().cloned().unwrap_or_default());
        let (content, sections) = mask_cdata_sections(content.as_bytes(), true)?;
        let content = pcre(r"#<esi\:remove>.*?</esi\:remove>#s")?
            .replace(&content, b"")
            .map_err(match_error)?;
        let content = pcre(r"#<esi\:comment[^>]+>#s")?
            .replace(&content, b"")
            .map_err(match_error)?;

        let boundary = AbstractSurrogate::generate_body_eval_boundary()?;
        let mut chunks = split_capture(
            &pcre(r"#(<esi\:include\s+(.*?)\s*(?:/|</esi\:include)>)#")?,
            &content,
        )?;

        let options_pattern = pcre(r#"/(src|onerror|alt)="([^"]*?)"/"#)?;
        let mut i = 1;
        while i + 1 < chunks.len() {
            let options = tag_options(&options_pattern, &chunks[i + 1])?;
            let option = |name: &[u8]| {
                options
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, v)| v.clone())
            };

            // a tag without a readable "src" attribute, like one printed in a JSON string, is left as is
            if let Some(src) = option(b"src") {
                let mut chunk = boundary.as_bytes().to_vec();
                chunk.extend_from_slice(&src);
                chunk.push(b'\n');
                chunk.extend(option(b"alt").unwrap_or_default());
                chunk.push(b'\n');
                if option(b"onerror").as_deref() == Some(b"continue") {
                    chunk.push(b'1');
                }
                chunk.push(b'\n');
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
                .set(b"X-Body-Eval", "ESI", true)
                .map_err(foundation)
        })?;

        // remove ESI/1.0 from the Surrogate-Control header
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
