//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapRenderer.php:
//! the `<script type="importmap">` tag, the polyfill, the preloads and
//! the entrypoint imports.
//!
//! Upstream adds `preload` links to the request's `_links` attribute when
//! symfony/web-link is installed: here with the feature `web-link`, for
//! a renderer that has a request stack. Only the `UTF-8`
//! charset is supported; another is refused when the renderer is made.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapRenderer.php

use std::fmt;
use std::sync::Arc;

use php_value::json::{
    self, JSON_FORCE_OBJECT, JSON_HEX_TAG, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR,
    JSON_UNESCAPED_SLASHES,
};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_asset::Packages;
#[cfg(feature = "web-link")]
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack::RequestStack;
#[cfg(feature = "web-link")]
use symfony_web_link::{GenericLinkProvider, Link};

use super::ImportMapGenerator;
use crate::exception::{Class, Error, Result};
use crate::php::{
    Quotes, addcslashes, addslashes, compile, group, htmlspecialchars, preg_replace_callback,
    strtr_bytes,
};

// https://generator.jspm.io/#S2NnYGAIzSvJLMlJTWEAAMYOgCAOAA
const DEFAULT_ES_MODULE_SHIMS_POLYFILL_URL: &[u8] =
    b"https://ga.jspm.io/npm:es-module-shims@1.10.0/dist/es-module-shims.js";
const DEFAULT_ES_MODULE_SHIMS_POLYFILL_INTEGRITY: &[u8] =
    b"sha384-ie1x72Xck445i0j4SlNJ5W5iGeL3Dpa0zD48MZopgWsjNB/lt60SuG1iduZGNnJn";

/// `LOADER_JSON`, around the path.
const LOADER_JSON: (&[u8], &[u8]) = (
    b"export default (async()=>await(await fetch(`",
    b"`)).json())()",
);
/// `LOADER_CSS`, around the path.
const LOADER_CSS: (&[u8], &[u8]) = (
    b"document.head.appendChild(Object.assign(document.createElement(`link`),{rel:`stylesheet`,href:`",
    b"`}))",
);

const CLASS: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapRenderer";

/// `ImportMapGenerator::getImportMapData()`, which upstream's renderer
/// tests mock.
pub trait ImportMapData: Send + Sync {
    /// `getImportMapData($entrypointNames)`.
    fn get_import_map_data(&self, entrypoint_names: &[&[u8]]) -> Result<PhpArray>;
}

impl ImportMapData for ImportMapGenerator {
    fn get_import_map_data(&self, entrypoint_names: &[&[u8]]) -> Result<PhpArray> {
        Self::get_import_map_data(self, entrypoint_names)
    }
}

/// `class ImportMapRenderer`.
pub struct ImportMapRenderer {
    import_map_generator: Arc<dyn ImportMapData>,
    asset_packages: Option<Packages>,
    polyfill_import_name: Option<Vec<u8>>,
    script_attributes: PhpArray,
    request_stack: Option<RequestStack>,
}

impl fmt::Debug for ImportMapRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapRenderer").finish_non_exhaustive()
    }
}

impl ImportMapRenderer {
    /// `new ImportMapRenderer($importMapGenerator, $assetPackages,
    /// $charset, $polyfillImportName, $scriptAttributes)`; upstream's
    /// defaults are no packages, `UTF-8`, no polyfill (`false`) and no
    /// attributes.
    pub fn new(
        import_map_generator: Arc<dyn ImportMapData>,
        asset_packages: Option<Packages>,
        charset: &str,
        polyfill_import_name: Option<Vec<u8>>,
        script_attributes: PhpArray,
    ) -> Result<Self> {
        if !charset.eq_ignore_ascii_case("UTF-8") {
            return Err(Error::new(
                Class::Unsupported,
                format!("{CLASS}: the charset \"{charset}\" is not supported (only UTF-8)"),
            ));
        }
        Ok(Self {
            import_map_generator,
            asset_packages,
            polyfill_import_name,
            script_attributes,
            request_stack: None,
        })
    }

    /// The constructor's `$requestStack`: with the feature `web-link`,
    /// `render()` adds the preload links to the current request.
    #[must_use]
    pub fn with_request_stack(mut self, request_stack: Option<RequestStack>) -> Self {
        self.request_stack = request_stack;
        self
    }

    /// `render($entryPoint, $attributes)`: the HTML for these
    /// entrypoints.
    pub fn render(&self, entry_point: &[&[u8]], attributes: &PhpArray) -> Result<Vec<u8>> {
        let import_map_data = self.import_map_generator.get_import_map_data(entry_point)?;
        let Collected {
            import_map,
            module_preloads,
            web_links,
            mut polyfill_path,
        } = self.collect(&import_map_data)?;

        let mut output = Vec::new();
        for (url, r#as) in &web_links {
            if *r#as == "style" {
                output.extend_from_slice(b"\n<link rel=\"stylesheet\" href=\"");
                output.extend(escape_attribute_value(url, Quotes::Double, true));
                output.extend_from_slice(b"\">");
            }
        }

        #[cfg(feature = "web-link")]
        if let Some(request) = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        {
            add_web_link_preloads(&request, &web_links);
        }

        let script_attributes = if attributes.is_empty() && self.script_attributes.is_empty() {
            Vec::new()
        } else {
            let mut joined = b" ".to_vec();
            joined.extend(self.create_attributes_string(attributes, AttributeStyle::Html)?);
            joined
        };

        let import_map_json = encode_import_map(import_map)?;
        output.extend_from_slice(b"\n<script type=\"importmap\"");
        output.extend_from_slice(&script_attributes);
        output.extend_from_slice(b">\n");
        output.extend_from_slice(import_map_json.as_bytes());
        output.extend_from_slice(b"\n</script>");

        if let Some(polyfill_import_name) = &self.polyfill_import_name
            && polyfill_path.is_none()
        {
            if polyfill_import_name.as_slice() != b"es-module-shims" {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        r#"The JavaScript module polyfill was not found in your import map. Either disable the polyfill or run "php bin/console importmap:require "{}"" to install it."#,
                        String::from_utf8_lossy(polyfill_import_name)
                    ),
                ));
            }

            // a fallback for the default polyfill in case it's not in the importmap
            polyfill_path = Some(DEFAULT_ES_MODULE_SHIMS_POLYFILL_URL.to_vec());
        }

        if let Some(polyfill_path) = polyfill_path.filter(|path| truthy(path)) {
            let mut polyfill_attributes = union(attributes, &self.script_attributes);

            // Add security attributes for the default polyfill hosted on jspm.io
            if polyfill_path == DEFAULT_ES_MODULE_SHIMS_POLYFILL_URL {
                let mut security = PhpArray::new();
                security.insert(
                    Key::from_bytes(b"crossorigin"),
                    string(b"anonymous".to_vec()),
                );
                security.insert(
                    Key::from_bytes(b"integrity"),
                    string(DEFAULT_ES_MODULE_SHIMS_POLYFILL_INTEGRITY.to_vec()),
                );
                polyfill_attributes = union(&security, &polyfill_attributes);
            }

            // The CSP nonce changes per request and must not be baked into the inlined script
            // body — otherwise the rendered <head> changes on every render, which breaks Turbo's
            // <head> signature check and any cache that keys on the response body. Propagate it
            // at runtime from the parent <script> element instead.
            polyfill_attributes.remove(&Key::from_bytes(b"nonce"));

            output.extend(self.polyfill_script(
                &script_attributes,
                &polyfill_path,
                &polyfill_attributes,
            )?);
        }

        for url in &module_preloads {
            output.extend_from_slice(b"\n<link rel=\"modulepreload\" href=\"");
            output.extend(escape_attribute_value(url, Quotes::Double, true));
            output.extend_from_slice(b"\">");
        }

        if !entry_point.is_empty() {
            output.extend_from_slice(b"\n<script type=\"module\"");
            output.extend_from_slice(&script_attributes);
            output.extend_from_slice(b">");
            for &entry_point_name in entry_point {
                let entry_point_name =
                    escape_attribute_value(entry_point_name, Quotes::Double, true);

                output.extend_from_slice(b"import '");
                output.extend(strtr_bytes(&entry_point_name, &[(b'\'', b"\\'")]));
                output.extend_from_slice(b"';");
            }
            output.extend_from_slice(b"</script>");
        }

        Ok(output)
    }

    /// The polyfill's `<script>`: it loads the polyfill when the browser
    /// has no import maps.
    fn polyfill_script(
        &self,
        script_attributes: &[u8],
        polyfill_path: &[u8],
        polyfill_attributes: &PhpArray,
    ) -> Result<Vec<u8>> {
        let mut output = Vec::new();
        output.extend_from_slice(b"<script");
        output.extend_from_slice(script_attributes);
        output.extend_from_slice(
            b">\nif (!HTMLScriptElement.supports || !HTMLScriptElement.supports('importmap')) (function () {\n    const script = document.createElement('script');\n    script.src = '",
        );
        output.extend(escape_attribute_value(polyfill_path, Quotes::None, false));
        output.extend_from_slice(
            b"';\n    if (document.currentScript?.nonce) script.nonce = document.currentScript.nonce;\n    ",
        );
        output.extend(
            self.create_attributes_string(polyfill_attributes, AttributeStyle::JavaScript)?,
        );
        output.extend_from_slice(b"\n    document.head.appendChild(script);\n})();\n</script>");
        Ok(output)
    }

    /// The loop over the importmap data: the import map, the module
    /// preloads, the web links and the polyfill's path.
    fn collect(&self, import_map_data: &PhpArray) -> Result<Collected> {
        let mut import_map = PhpArray::new();
        let mut module_preloads: Vec<Vec<u8>> = Vec::new();
        let mut web_links: Vec<(Vec<u8>, &str)> = Vec::new();
        let mut polyfill_path: Option<Vec<u8>> = None;
        for (import_name, data) in import_map_data.iter() {
            let Value::Array(data) = data else {
                return Err(Error::new(
                    Class::Unsupported,
                    format!("{CLASS}::render(): an import map entry is not an array"),
                ));
            };
            let mut path = field(data, "path")?;

            if let Some(asset_packages) = &self.asset_packages {
                // ltrim so the subdirectory (if needed) can be prepended
                path = asset_packages.get_url(ltrim_slash(&path), None)?;
            }

            // if this represents the polyfill, hide it from the import map
            if let (Key::Str(name), Some(polyfill)) = (import_name, &self.polyfill_import_name)
                && name.as_bytes() == polyfill.as_slice()
            {
                polyfill_path = Some(path);
                continue;
            }

            // for subdirectories or CDNs, the import name needs to be the full URL
            let mut import_name = key_bytes(import_name);
            if import_name.starts_with(b"/")
                && let Some(asset_packages) = &self.asset_packages
            {
                import_name = asset_packages.get_url(ltrim_slash(&import_name), None)?;
            }
            let import_key = Key::from_bytes(&import_name);

            let preload = data
                .get(&Key::from_bytes(b"preload"))
                .is_some_and(Value::is_truthy);
            let r#type = field(data, "type")?;
            if r#type == b"json" {
                import_map.insert(import_key, string(create_loader_url(LOADER_JSON, &path)));
                if preload {
                    set_link(&mut web_links, &path, "fetch");
                }
            } else if r#type != b"css" {
                import_map.insert(import_key, string(path.clone()));
                if preload && !module_preloads.contains(&path) {
                    module_preloads.push(path);
                }
            } else if preload {
                set_link(&mut web_links, &path, "style");
                // importmap entry is a noop
                import_map.insert(import_key, string(b"data:application/javascript,".to_vec()));
            } else {
                import_map.insert(import_key, string(create_loader_url(LOADER_CSS, &path)));
            }
        }

        Ok(Collected {
            import_map,
            module_preloads,
            web_links,
            polyfill_path,
        })
    }

    /// `createAttributesString($attributes, $pattern, $glue, $flags)`:
    /// the attributes and the renderer's script attributes; `true` is
    /// the attribute's name, and `name="name"` is written `name`.
    fn create_attributes_string(
        &self,
        attributes: &PhpArray,
        style: AttributeStyle,
    ) -> Result<Vec<u8>> {
        let mut attribute_string: Vec<u8> = Vec::new();

        let attributes = union(attributes, &self.script_attributes);
        let set = |name: &[u8]| {
            attributes
                .get(&Key::from_bytes(name))
                .is_some_and(|value| !matches!(value, Value::Null))
        };
        if set(b"src") || set(b"type") {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    r#"The "src" and "type" attributes are not allowed on the <script> tag rendered by "{CLASS}"."#
                ),
            ));
        }

        let (quotes, substitute) = match style {
            AttributeStyle::Html => (Quotes::Double, true),
            AttributeStyle::JavaScript => (Quotes::None, false),
        };
        for (name, value) in attributes.iter() {
            if !attribute_string.is_empty() {
                attribute_string.extend_from_slice(match style {
                    AttributeStyle::Html => b" ",
                    AttributeStyle::JavaScript => b"\n    ",
                });
            }
            let name = key_bytes(name);
            let value = match value {
                Value::Bool(true) => name.clone(),
                other => scalar_text(other)?,
            };
            let name = escape_attribute_value(&name, quotes, substitute);
            let value = escape_attribute_value(&value, quotes, substitute);
            match style {
                AttributeStyle::Html => {
                    attribute_string.extend(name);
                    attribute_string.extend_from_slice(b"=\"");
                    attribute_string.extend(value);
                    attribute_string.push(b'"');
                }
                AttributeStyle::JavaScript => {
                    attribute_string.extend_from_slice(b"script.setAttribute('");
                    attribute_string.extend(name);
                    attribute_string.extend_from_slice(b"', '");
                    attribute_string.extend(value);
                    attribute_string.extend_from_slice(b"');");
                }
            }
        }

        let pattern = compile(br#"/\b([^ =]++)="\1"/"#)?;
        match preg_replace_callback(&pattern, &attribute_string, |subject, groups| {
            Ok(group(subject, groups, 1).unwrap_or_default().to_vec())
        }) {
            Ok(result) => result,
            // preg_replace() gives null, which the string return type refuses.
            Err(failed) => Err(Error::new(Class::PhpError, failed.0)),
        }
    }
}

/// What [`ImportMapRenderer::collect`] gathers.
struct Collected {
    import_map: PhpArray,
    module_preloads: Vec<Vec<u8>>,
    web_links: Vec<(Vec<u8>, &'static str)>,
    polyfill_path: Option<Vec<u8>>,
}

/// The two ways `createAttributesString()` is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributeStyle {
    /// `name="value"`, joined by a space, `ENT_COMPAT | ENT_SUBSTITUTE`.
    Html,
    /// `script.setAttribute('name', 'value');`, one per line,
    /// `ENT_NOQUOTES` (and `addslashes()`).
    JavaScript,
}

/// `escapeAttributeValue($value, $flags)`: `htmlspecialchars()`, then
/// `addslashes()` with `ENT_NOQUOTES`.
fn escape_attribute_value(value: &[u8], quotes: Quotes, substitute: bool) -> Vec<u8> {
    let value = htmlspecialchars(value, quotes, substitute);
    if quotes == Quotes::None {
        addslashes(&value)
    } else {
        value
    }
}

/// `createLoaderUrl($loader, $path)`.
fn create_loader_url(loader: (&[u8], &[u8]), path: &[u8]) -> Vec<u8> {
    let loader = [loader.0, &addcslashes(path, b"\\`$"), loader.1].concat();

    // Polyfills like es-module-shims inline the URL in single-quoted strings without escaping it
    let mut url = b"data:application/javascript,".to_vec();
    url.extend(strtr_bytes(
        &loader,
        &[
            (b'%', b"%25"),
            (b'#', b"%23"),
            (b'\'', b"%27"),
            (b'\\', b"%5C"),
        ],
    ));
    url
}

/// `json_encode(['imports' => $importMap ?: new \stdClass()],
/// JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES |
/// JSON_HEX_TAG)`.
fn encode_import_map(import_map: PhpArray) -> Result<String> {
    // An empty map is an object: the only array then is the empty one.
    let force_object = if import_map.is_empty() {
        JSON_FORCE_OBJECT
    } else {
        0
    };
    let mut root = PhpArray::new();
    root.insert(Key::from_bytes(b"imports"), Value::Array(import_map));
    let flags = JSON_THROW_ON_ERROR
        | JSON_PRETTY_PRINT
        | JSON_UNESCAPED_SLASHES
        | JSON_HEX_TAG
        | force_object;
    match json::encode(&Value::Array(root), flags, 512) {
        Ok(json::Encoded {
            json: Some(json), ..
        }) => Ok(json),
        Ok(_) => Err(Error::new(Class::Json, "json_encode() failed")),
        Err(failure) => Err(Error::new(Class::Json, format!("{failure:?}"))),
    }
}

/// `addWebLinkPreloads($request, $links)`.
#[cfg(feature = "web-link")]
fn add_web_link_preloads(request: &RequestHandle, links: &[(Vec<u8>, &'static str)]) {
    let links = links.iter().map(|(url, r#as)| {
        let link =
            Link::new(Some("preload"), &String::from_utf8_lossy(url)).with_attribute("as", *r#as);
        Arc::new(if *r#as == "fetch" {
            link.with_attribute("crossorigin", "anonymous")
        } else {
            link
        })
    });
    request.with_mut(|request| {
        let current = request.attributes().get("_links", Value::Null);
        let provider = if current.is_null() {
            GenericLinkProvider::new(links)
        } else {
            let Some(provider) = GenericLinkProvider::of(&current) else {
                return;
            };
            links.fold(provider, |provider, link| provider.with_link(link))
        };
        request.attributes_mut().set("_links", provider.value());
    });
}

/// `$webLinks[$path] = $as`: replaces in place, or appends.
fn set_link(web_links: &mut Vec<(Vec<u8>, &'static str)>, path: &[u8], r#as: &'static str) {
    let key = Key::from_bytes(path);
    match web_links
        .iter_mut()
        .find(|(url, _)| Key::from_bytes(url) == key)
    {
        Some(link) => link.1 = r#as,
        None => web_links.push((path.to_vec(), r#as)),
    }
}

/// `$first + $second`: the keys of `second` that `first` lacks, after
/// `first`.
fn union(first: &PhpArray, second: &PhpArray) -> PhpArray {
    let mut merged = first.clone();
    for (key, value) in second.iter() {
        if !merged.contains_key(key) {
            merged.insert(key.clone(), value.clone());
        }
    }
    merged
}

/// `$data[$name]` as a string.
fn field(data: &PhpArray, name: &str) -> Result<Vec<u8>> {
    match data.get(&Key::from_bytes(name.as_bytes())) {
        Some(value) => scalar_text(value),
        None => Err(Error::new(
            Class::Unsupported,
            format!(r#"{CLASS}::render(): an import map entry has no "{name}""#),
        )),
    }
}

/// A scalar as PHP's string conversion gives it (`false` and null are
/// `''`); an array or object is refused.
fn scalar_text(value: &Value) -> Result<Vec<u8>> {
    match value {
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Int(number) => Ok(number.to_string().into_bytes()),
        Value::String(text) => Ok(text.as_bytes().to_vec()),
        _ => Err(Error::new(
            Class::Unsupported,
            format!("{CLASS}: an attribute or import map value is not a scalar"),
        )),
    }
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(number) => number.to_string().into_bytes(),
        Key::Str(text) => text.as_bytes().to_vec(),
    }
}

fn string(bytes: Vec<u8>) -> Value {
    Value::from(PhpString::from(bytes))
}

/// `ltrim($path, '/')`.
fn ltrim_slash(mut path: &[u8]) -> &[u8] {
    while let Some(rest) = path.strip_prefix(b"/") {
        path = rest;
    }
    path
}

/// A string's truthiness (`''` and `'0'` are false).
fn truthy(text: &[u8]) -> bool {
    !text.is_empty() && text != b"0"
}
