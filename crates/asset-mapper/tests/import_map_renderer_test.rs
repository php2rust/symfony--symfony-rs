//! Port of ImportMap/ImportMapRendererTest.php.
//!
//! Each test makes upstream's checks; `recorded_render_output` also
//! compares the whole HTML of every configuration with what PHP wrote
//! (tests/data/renderer.json, `scripts/record.sh asset-mapper-renderer`).
//! The generator mock is [`Generator`]; the `Packages` stub is a real
//! `Packages` whose default package answers as the stub does.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapRendererTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use php2rs_rustfony_asset_mapper::import_map::{ImportMapData, ImportMapRenderer};
use rstest::rstest;
use symfony_asset::{PackageInterface, Packages};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_web_link::GenericLinkProvider;

use crate::common::{TestResult, s, set_launcher};

/// A `createMock(ImportMapGenerator::class)` whose `getImportMapData()`
/// answers `data` and records its arguments (`expects($this->once())`).
struct Generator {
    data: Mutex<PhpArray>,
    calls: Mutex<Vec<Vec<Vec<u8>>>>,
    polyfills: Mutex<Vec<Option<Vec<u8>>>>,
}

impl Generator {
    fn new(data: PhpArray) -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::new(data),
            calls: Mutex::default(),
            polyfills: Mutex::default(),
        })
    }

    /// `$importMapData = $data`.
    fn set_data(&self, data: PhpArray) {
        *self.data.lock().unwrap_or_else(PoisonError::into_inner) = data;
    }

    fn calls(&self) -> Vec<Vec<Vec<u8>>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ImportMapData for Generator {
    fn get_import_map_data(
        &self,
        entrypoint_names: &[&[u8]],
        polyfill_import_name: Option<&[u8]>,
    ) -> php2rs_rustfony_asset_mapper::Result<PhpArray> {
        self.polyfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(polyfill_import_name.map(<[u8]>::to_vec));
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entrypoint_names.iter().map(|name| name.to_vec()).collect());
        Ok(self
            .data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }
}

/// The `Packages` stub's `getUrl()`: as the test's callback, or a bare
/// stub's `''`.
struct StubPackage {
    subdirectory: bool,
}

impl PackageInterface for StubPackage {
    fn get_version(&self, _path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn get_url(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        if !self.subdirectory {
            return Ok(Vec::new());
        }
        // try to imitate the behavior of the real service
        if path.starts_with(b"http") || path.starts_with(b"/") {
            return Ok(path.to_vec());
        }

        Ok([b"/subdirectory/".as_slice(), path].concat())
    }
}

fn packages(subdirectory: bool) -> Packages {
    Packages::new(Some(Arc::new(StubPackage { subdirectory })), [])
}

fn string(text: &str) -> Value {
    Value::from(PhpString::from(text.as_bytes().to_vec()))
}

/// Importmap data rows: (import name, path, type, preload).
fn data(rows: &[(&str, &str, &str, bool)]) -> PhpArray {
    let mut out = PhpArray::new();
    for &(name, path, r#type, preload) in rows {
        let mut entry = PhpArray::new();
        entry.insert(Key::from_bytes(b"path"), string(path));
        entry.insert(Key::from_bytes(b"type"), string(r#type));
        if preload {
            entry.insert(Key::from_bytes(b"preload"), Value::Bool(true));
        }
        out.insert(Key::from_bytes(name.as_bytes()), Value::Array(entry));
    }
    out
}

fn attributes(pairs: &[(&str, Value)]) -> PhpArray {
    let mut out = PhpArray::new();
    for (name, value) in pairs {
        out.insert(Key::from_bytes(name.as_bytes()), value.clone());
    }
    out
}

/// `$data[$name][$key] = $value`.
fn with(mut data: PhpArray, name: &str, key: &str, value: Value) -> PhpArray {
    let name = Key::from_bytes(name.as_bytes());
    let mut entry = match data.get(&name) {
        Some(Value::Array(entry)) => entry.clone(),
        _ => PhpArray::new(),
    };
    entry.insert(Key::from_bytes(key.as_bytes()), value);
    data.insert(name, Value::Array(entry));
    data
}

fn with_integrity(data: PhpArray, rows: &[(&str, &str)]) -> PhpArray {
    rows.iter().fold(data, |data, (name, integrity)| {
        with(data, name, "integrity", string(integrity))
    })
}

fn basic_render_data() -> PhpArray {
    let data = data(&[
        (
            "app_js_preload",
            "/assets/app-preload-d1g35t.js",
            "js",
            true,
        ),
        (
            "app_js_no_preload",
            "/assets/app-nopreload-d1g35t.js",
            "js",
            false,
        ),
        (
            "app_css_preload",
            "/assets/styles/app-preload-d1g35t.css",
            "css",
            true,
        ),
        (
            "app_css_no_preload",
            "/assets/styles/app-nopreload-d1g35t.css",
            "css",
            false,
        ),
        (
            "remote_js",
            "https://cdn.example.com/assets/remote-d1g35t.js",
            "js",
            false,
        ),
        (
            "es-module-shim",
            "https://ga.jspm.io/npm:es-module-shims",
            "js",
            false,
        ),
        (
            "/assets/implicitly-added",
            "/assets/implicitly-added-d1g35t.js",
            "js",
            false,
        ),
    ]);
    with_integrity(
        data,
        &[
            ("app_js_preload", "sha384-preload"),
            ("app_js_no_preload", "sha384-nopreload"),
        ],
    )
}

/// `createBasicImportMapGenerator()`.
fn create_basic_import_map_generator() -> Arc<Generator> {
    Generator::new(data(&[
        ("app", "app.js", "js", false),
        (
            "es-module-shims",
            "https://polyfillUrl.example",
            "js",
            false,
        ),
    ]))
}

fn preload_links_data() -> PhpArray {
    data(&[
        (
            "app_js_preload",
            "/assets/app-preload-d1g35t.js",
            "js",
            true,
        ),
        (
            "app_css_preload",
            "/assets/styles/app-preload-d1g35t.css",
            "css",
            true,
        ),
        (
            "app_css_no_preload",
            "/assets/styles/app-nopreload-d1g35t.css",
            "css",
            false,
        ),
    ])
}

fn loaders_data() -> PhpArray {
    data(&[
        ("app.css", "/assets/app.css", "css", false),
        ("app.json", "/assets/app.json", "json", false),
        (
            "odd.css",
            "/assets/it's `100%` #1 \\ ${x}.css",
            "css",
            false,
        ),
    ])
}

fn renderer(
    generator: Arc<Generator>,
    asset_packages: Option<Packages>,
    polyfill_import_name: Option<&str>,
    script_attributes: PhpArray,
) -> php2rs_rustfony_asset_mapper::Result<ImportMapRenderer> {
    ImportMapRenderer::new(
        generator,
        asset_packages,
        "UTF-8",
        polyfill_import_name.map(|name| name.as_bytes().to_vec()),
        script_attributes,
    )
}

fn contains(html: &str, needle: &str) -> bool {
    html.contains(needle)
}

#[test]
fn testBasicRender() -> TestResult {
    let import_map_generator = Generator::new(basic_render_data());
    let renderer = renderer(
        Arc::clone(&import_map_generator),
        Some(packages(true)),
        Some("es-module-shim"),
        PhpArray::new(),
    )?;
    let html = s(&renderer.render(&[b"app"], &PhpArray::new())?);
    assert_eq!(import_map_generator.calls(), vec![vec![b"app".to_vec()]]);

    assert!(contains(&html, r#"<script type="importmap">"#));
    // polyfill is rendered as a normal script tag
    assert!(contains(
        &html,
        "script.src = 'https://ga.jspm.io/npm:es-module-shims';"
    ));
    // and is hidden from the import map
    assert!(!contains(&html, r#""es-module-shim""#));
    assert!(contains(&html, "import 'app';"));

    // preloaded js file
    assert!(contains(
        &html,
        r#""app_js_preload": "/subdirectory/assets/app-preload-d1g35t.js","#
    ));
    assert!(contains(
        &html,
        r#""/subdirectory/assets/app-preload-d1g35t.js": "sha384-preload""#
    ));
    assert!(contains(
        &html,
        r#"<link rel="modulepreload" href="/subdirectory/assets/app-preload-d1g35t.js" integrity="sha384-preload">"#
    ));
    // non-preloaded js file
    assert!(contains(
        &html,
        r#""app_js_no_preload": "/subdirectory/assets/app-nopreload-d1g35t.js","#
    ));
    assert!(contains(
        &html,
        r#""/subdirectory/assets/app-nopreload-d1g35t.js": "sha384-nopreload""#
    ));
    assert!(!contains(
        &html,
        r#"<link rel="modulepreload" href="/assets/subdirectory/app-nopreload-d1g35t.js">"#
    ));
    // preloaded css file
    assert!(contains(
        &html,
        r#""app_css_preload": "data:application/javascript,"#
    ));
    assert!(contains(
        &html,
        r#"<link rel="stylesheet" href="/subdirectory/assets/styles/app-preload-d1g35t.css">"#
    ));
    // non-preloaded CSS file
    assert!(contains(
        &html,
        r#""app_css_no_preload": "data:application/javascript,document.head.appendChild(Object.assign(document.createElement(`link`),{rel:`stylesheet`,href:`/subdirectory/assets/styles/app-nopreload-d1g35t.css`}))"#
    ));
    assert!(!contains(
        &html,
        r#"<link rel="stylesheet" href="/subdirectory/assets/styles/app-nopreload-d1g35t.css">"#
    ));
    // remote js
    assert!(contains(
        &html,
        r#""remote_js": "https://cdn.example.com/assets/remote-d1g35t.js""#
    ));
    // both the key and value are prefixed with the subdirectory
    assert!(contains(
        &html,
        r#""/subdirectory/assets/implicitly-added": "/subdirectory/assets/implicitly-added-d1g35t.js""#
    ));
    Ok(())
}

#[test]
fn testNoPolyfill() -> TestResult {
    let generator = create_basic_import_map_generator();
    let renderer = renderer(Arc::clone(&generator), None, None, PhpArray::new())?;
    assert!(!contains(
        &s(&renderer.render(&[], &PhpArray::new())?),
        "https://ga.jspm.io/npm:es-module-shims"
    ));
    assert_eq!(generator.calls().len(), 1);
    Ok(())
}

#[test]
fn testDefaultPolyfillUsedIfNotInImportmap() -> TestResult {
    let import_map_generator = Generator::new(PhpArray::new());

    let renderer = renderer(
        Arc::clone(&import_map_generator),
        Some(packages(false)),
        Some("es-module-shims"),
        PhpArray::new(),
    )?;
    let html = s(&renderer.render(&[b"app"], &PhpArray::new())?);
    assert_eq!(import_map_generator.calls(), vec![vec![b"app".to_vec()]]);
    assert!(contains(
        &html,
        "script.src = 'https://ga.jspm.io/npm:es-module-shims@"
    ));
    assert!(contains(
        &html,
        "script.setAttribute('crossorigin', 'anonymous');\n    script.setAttribute('integrity', 'sha384-"
    ));
    Ok(())
}

#[test]
fn testCustomScriptAttributes() -> TestResult {
    let renderer = renderer(
        create_basic_import_map_generator(),
        None,
        Some("es-module-shims"),
        attributes(&[
            ("something", Value::Bool(true)),
            ("data-turbo-track", string("reload")),
        ]),
    )?;
    let html = s(&renderer.render(&[], &PhpArray::new())?);
    assert!(contains(
        &html,
        r#"<script type="importmap" something data-turbo-track="reload">"#
    ));
    assert!(contains(
        &html,
        r#"<script something data-turbo-track="reload">"#
    ));
    assert!(contains(
        &html,
        "script.src = 'https://polyfillUrl.example';"
    ));
    assert!(contains(
        &html,
        "script.setAttribute('something', 'something');"
    ));
    assert!(contains(
        &html,
        "script.setAttribute('data-turbo-track', 'reload');"
    ));
    Ok(())
}

/// `preg_replace('/ nonce="[^"]*"/', '', $html)`.
fn strip_wrapper_nonce(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find(" nonce=\"") {
        let after = &rest[start + " nonce=\"".len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        out.push_str(&rest[..start]);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[test]
fn testPolyfillBodyIsStableAcrossRequestsWithDifferentNonces() -> TestResult {
    // Two renders with distinct CSP nonces must produce byte-identical HTML except for the
    // literal `nonce="..."` attribute on the wrapper <script> tags. Anything else differing
    // means the per-request value leaked into the rendered body and would break Turbo's
    // <head> element signature check plus any body-keyed HTTP cache.
    let renderer1 = renderer(
        create_basic_import_map_generator(),
        None,
        Some("es-module-shims"),
        PhpArray::new(),
    )?;
    let renderer2 = renderer(
        create_basic_import_map_generator(),
        None,
        Some("es-module-shims"),
        PhpArray::new(),
    )?;

    let html1 = s(&renderer1.render(&[], &attributes(&[("nonce", string("aaaaaaaa"))]))?);
    let html2 = s(&renderer2.render(&[], &attributes(&[("nonce", string("bbbbbbbb"))]))?);

    assert_eq!(strip_wrapper_nonce(&html1), strip_wrapper_nonce(&html2));

    // Sanity-check that the runtime propagation hook is in the rendered body, otherwise CSP
    // would block the dynamically-created polyfill <script> on strict policies without
    // 'strict-dynamic'.
    assert!(contains(&html1, "document.currentScript?.nonce"));
    Ok(())
}

#[test]
fn testWithEntrypoint() -> TestResult {
    let renderer1 = renderer(
        create_basic_import_map_generator(),
        None,
        None,
        PhpArray::new(),
    )?;
    assert!(contains(
        &s(&renderer1.render(&[b"application"], &PhpArray::new())?),
        "<script type=\"module\">import 'application';</script>"
    ));

    let renderer2 = renderer(
        create_basic_import_map_generator(),
        None,
        None,
        PhpArray::new(),
    )?;
    assert!(contains(
        &s(&renderer2.render(&[b"application's"], &PhpArray::new())?),
        "<script type=\"module\">import 'application\\'s';</script>"
    ));

    let renderer3 = renderer(
        create_basic_import_map_generator(),
        None,
        None,
        PhpArray::new(),
    )?;
    let html = s(&renderer3.render(&[b"foo", b"bar"], &PhpArray::new())?);
    assert!(contains(&html, "import 'foo';"));
    assert!(contains(&html, "import 'bar';"));
    Ok(())
}

/// The `imports` object of the rendered `<script type="importmap">`
/// (`preg_match('{<script type="importmap">(.*?)</script>}s')` and
/// `json_decode()`).
fn imports(html: &str) -> Option<serde_json::Value> {
    let start = html.find("<script type=\"importmap\">")? + "<script type=\"importmap\">".len();
    let end = start + html.get(start..)?.find("</script>")?;
    let json: serde_json::Value = serde_json::from_str(html.get(start..end)?).ok()?;
    json.get("imports").cloned()
}

#[test]
fn testLoadersCanBeInlinedInSingleQuotedJavaScriptStrings() -> TestResult {
    let renderer = renderer(Generator::new(loaders_data()), None, None, PhpArray::new())?;
    let imports = imports(&s(&renderer.render(&[], &PhpArray::new())?));
    let import = |name: &str| {
        imports
            .as_ref()
            .and_then(|imports| imports.get(name))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };

    assert_eq!(
        import("app.css").as_deref(),
        Some(
            "data:application/javascript,document.head.appendChild(Object.assign(document.createElement(`link`),{rel:`stylesheet`,href:`/assets/app.css`}))"
        )
    );
    assert_eq!(
        import("app.json").as_deref(),
        Some(
            "data:application/javascript,export default (async()=>await(await fetch(`/assets/app.json`)).json())()"
        )
    );
    assert_eq!(
        import("odd.css").as_deref(),
        Some(
            "data:application/javascript,document.head.appendChild(Object.assign(document.createElement(`link`),{rel:`stylesheet`,href:`/assets/it%27s %5C`100%25%5C` %231 %5C%5C %5C${x}.css`}))"
        )
    );
    Ok(())
}

#[test]
fn testItAddsPreloadLinks() -> TestResult {
    let request = Handle::new(Request::create("/foo")?);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let renderer = renderer(
        Generator::new(preload_links_data()),
        None,
        None,
        PhpArray::new(),
    )?
    .with_request_stack(Some(request_stack));
    renderer.render(&[b"app"], &PhpArray::new())?;

    let link_provider = request.with(|r| r.attributes().get("_links", Value::Null));
    let link_provider = GenericLinkProvider::of(&link_provider).expect("a GenericLinkProvider");
    let links = link_provider.get_links();
    assert_eq!(1, links.len());
    let link = links.first().expect("a link");
    assert_eq!(vec!["preload".to_owned()], link.get_rels());
    assert_eq!(
        &attributes(&[("as", string("style"))]),
        link.get_attributes()
    );
    assert_eq!("/assets/styles/app-preload-d1g35t.css", link.get_href());
    Ok(())
}

#[test]
fn testEmptyImportMapRendersAsJsonObject() -> TestResult {
    let import_map_generator = Generator::new(PhpArray::new());

    let renderer = renderer(
        Arc::clone(&import_map_generator),
        None,
        None,
        PhpArray::new(),
    )?;
    let html = s(&renderer.render(&[], &PhpArray::new())?);
    assert_eq!(import_map_generator.calls(), vec![Vec::<Vec<u8>>::new()]);

    assert!(contains(&html, r#""imports": {}"#));
    assert!(!contains(&html, r#""imports": []"#));
    Ok(())
}

#[test]
fn testThePolyfillNameIsHandedOverToTheGenerator() -> TestResult {
    let import_map_generator = Generator::new(PhpArray::new());

    renderer(
        Arc::clone(&import_map_generator),
        None,
        Some("es-module-shims"),
        PhpArray::new(),
    )?
    .render(&[b"app"], &PhpArray::new())?;

    assert_eq!(vec![vec![b"app".to_vec()]], import_map_generator.calls());
    let polyfills = import_map_generator
        .polyfills
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(vec![Some(b"es-module-shims".to_vec())], *polyfills);
    drop(polyfills);
    Ok(())
}

#[rstest]
#[case(
    true,
    "The JavaScript module polyfill was not found in your import map. Either disable the polyfill or run \"symfony console importmap:require \"custom-polyfill\"\" to install it."
)]
#[case(
    false,
    " bin/console importmap:require \"custom-polyfill\"\" to install it."
)]
fn testMissingPolyfillSuggestsCurrentLauncher(
    #[case] symfony_cli: bool,
    #[case] expected: &str,
) -> TestResult {
    set_launcher(symfony_cli);
    let renderer = renderer(
        Generator::new(PhpArray::new()),
        None,
        Some("custom-polyfill"),
        PhpArray::new(),
    )?;

    let error = renderer
        .render(&[], &PhpArray::new())
        .expect_err("the polyfill is missing");
    assert_eq!(
        php2rs_rustfony_asset_mapper::Class::InvalidArgument,
        error.class()
    );
    let message = error.message_lossy();
    assert!(message.contains(expected), "{message}");
    Ok(())
}

/// A preloaded CSS file, a loaded one and the polyfill.
fn css_and_polyfill_data() -> PhpArray {
    data(&[
        (
            "app_css_preload",
            "/assets/preloaded-d1g35t.css",
            "css",
            true,
        ),
        ("app_css", "/assets/loaded-d1g35t.css", "css", false),
        (
            "es-module-shims",
            "/assets/es-module-shims-d1g35t.js",
            "js",
            false,
        ),
    ])
}

/// The HTML for the entrypoint `app`.
fn render_app(
    data: PhpArray,
    polyfill: Option<&str>,
    script_attributes: PhpArray,
) -> php2rs_rustfony_asset_mapper::Result<String> {
    let renderer = renderer(Generator::new(data), None, polyfill, script_attributes)?;
    Ok(s(&renderer.render(&[b"app"], &PhpArray::new())?))
}

#[test]
fn testIntegrityIsRenderedForCssAndPolyfill() -> TestResult {
    let data = with_integrity(
        css_and_polyfill_data(),
        &[
            ("app_css_preload", "sha384-css-preload"),
            ("app_css", "sha384-css-loaded"),
            ("es-module-shims", "sha384-polyfill"),
        ],
    );
    let html = render_app(data, Some("es-module-shims"), PhpArray::new())?;

    // a preloaded stylesheet is rendered as a link tag
    assert!(contains(
        &html,
        r#"<link rel="stylesheet" href="/assets/preloaded-d1g35t.css" integrity="sha384-css-preload" crossorigin="anonymous">"#
    ));
    // a non preloaded one is injected by the loader
    assert!(contains(
        &html,
        "integrity:`sha384-css-loaded`,crossOrigin:`anonymous`"
    ));
    // and a self hosted polyfill carries its own
    assert!(contains(
        &html,
        "script.setAttribute('crossorigin', 'anonymous');\n    script.setAttribute('integrity', 'sha384-polyfill');"
    ));
    Ok(())
}

#[test]
fn testPolyfillWithIntegrityKeepsTheConfiguredCrossOrigin() -> TestResult {
    let data = with_integrity(
        data(&[(
            "es-module-shims",
            "/assets/es-module-shims-d1g35t.js",
            "js",
            false,
        )]),
        &[("es-module-shims", "sha384-polyfill")],
    );
    let html = render_app(
        data,
        Some("es-module-shims"),
        attributes(&[("crossorigin", string("use-credentials"))]),
    )?;

    assert!(contains(
        &html,
        "script.setAttribute('crossorigin', 'use-credentials');\n    script.setAttribute('integrity', 'sha384-polyfill');"
    ));
    assert!(!contains(&html, "anonymous"));
    Ok(())
}

#[test]
fn testCssLoaderEscapesTheIntegrity() -> TestResult {
    let data = with_integrity(
        data(&[("app_css", "/assets/loaded-d1g35t.css", "css", false)]),
        &[("app_css", "sha384-`${x}")],
    );
    let html = render_app(data, None, PhpArray::new())?;

    assert!(contains(&html, "integrity:`sha384-%5C`%5C${x}`"));
    Ok(())
}

#[test]
fn testIntegrityIsOmittedWhenNotComputed() -> TestResult {
    let html = render_app(
        css_and_polyfill_data(),
        Some("es-module-shims"),
        PhpArray::new(),
    )?;

    assert!(contains(
        &html,
        r#"<link rel="stylesheet" href="/assets/preloaded-d1g35t.css">"#
    ));
    assert!(!contains(&html, "integrity"));
    assert!(!contains(&html, "crossorigin"));
    assert!(!contains(&html, "crossOrigin"));
    Ok(())
}

/// The preload links that a render adds to two requests: the href and the
/// attributes of the one link of each.
fn links_of_two_requests(
    data: PhpArray,
) -> Result<Vec<(String, PhpArray)>, Box<dyn std::error::Error + Send + Sync>> {
    let request_stack = RequestStack::default();
    let renderer = renderer(Generator::new(data), None, None, PhpArray::new())?
        .with_request_stack(Some(request_stack.clone()));

    let mut found = Vec::new();
    for uri in ["/foo", "/bar"] {
        let request = Handle::new(Request::create(uri)?);
        request_stack.push(request.clone());
        renderer.render(&[b"app"], &PhpArray::new())?;

        let link_provider = request.with(|r| r.attributes().get("_links", Value::Null));
        let link_provider = GenericLinkProvider::of(&link_provider).ok_or("no link provider")?;
        let links = link_provider.get_links();
        assert_eq!(1, links.len());
        found.push((
            links[0].get_href().to_string(),
            links[0].get_attributes().clone(),
        ));
    }
    Ok(found)
}

fn preloaded_css() -> PhpArray {
    data(&[(
        "app_css_preload",
        "/assets/styles/app-preload-d1g35t.css",
        "css",
        true,
    )])
}

#[test]
fn testStylePreloadLinkMatchesTheStylesheetWhenIntegrityIsSet() -> TestResult {
    let data = with_integrity(preloaded_css(), &[("app_css_preload", "sha384-css")]);
    let expected = attributes(&[
        ("as", string("style")),
        ("crossorigin", string("anonymous")),
        ("integrity", string("sha384-css")),
    ]);
    for (_, link_attributes) in links_of_two_requests(data)? {
        assert_eq!(expected, link_attributes);
    }
    Ok(())
}

#[test]
fn testItAddsPreloadLinksOnEachRender() -> TestResult {
    let hrefs: Vec<String> = links_of_two_requests(preloaded_css())?
        .into_iter()
        .map(|(href, _)| href)
        .collect();
    assert_eq!(vec!["/assets/styles/app-preload-d1g35t.css"; 2], hrefs);
    Ok(())
}

/// The `Packages` stub of
/// `testRenderingAgainGivesTheSameHtmlAsANewRenderer`: `$urls[$path] ??
/// '/'.$path`.
#[derive(Clone, Default)]
struct UrlPackage(Arc<Mutex<Option<(&'static str, &'static str)>>>);

impl PackageInterface for UrlPackage {
    fn get_version(&self, _path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn get_url(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        let url = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(match url {
            Some((from, to)) if from.as_bytes() == path => to.as_bytes().to_vec(),
            _ => [b"/", path].concat(),
        })
    }
}

/// A change of `testRenderingAgainGivesTheSameHtmlAsANewRenderer`.
enum Change {
    Url(&'static str, &'static str),
    Data(&'static str, &'static str, Value),
}

#[test]
fn testRenderingAgainGivesTheSameHtmlAsANewRenderer() -> TestResult {
    let base = data(&[
        ("app", "/assets/app-d1g35t.js", "js", true),
        ("/assets/lazy.js", "/assets/lazy-d1g35t.js", "js", false),
        ("/assets/app.css", "/assets/app-d1g35t.css", "css", true),
        (
            "es-module-shims",
            "/assets/es-module-shims-d1g35t.js",
            "js",
            false,
        ),
    ]);
    let import_map_generator = Generator::new(base.clone());
    let urls = UrlPackage::default();
    let new_renderer = || {
        renderer(
            Arc::clone(&import_map_generator),
            Some(Packages::new(Some(Arc::new(urls.clone())), [])),
            Some("es-module-shims"),
            PhpArray::new(),
        )
    };
    let kept = new_renderer()?;
    let assert_same_html = |entry_point: &[u8], attributes: &PhpArray| -> TestResult<String> {
        let expected = s(&new_renderer()?.render(&[entry_point], attributes)?);
        assert_eq!(expected, s(&kept.render(&[entry_point], attributes)?));
        Ok(expected)
    };
    let changes = [
        Change::Url("assets/app-d1g35t.js", "/cdn/app-d1g35t.js"),
        Change::Url("assets/lazy.js", "/cdn/lazy.js"),
        Change::Url("assets/app-d1g35t.css", "/cdn/app-d1g35t.css"),
        Change::Url(
            "assets/es-module-shims-d1g35t.js",
            "/cdn/es-module-shims-d1g35t.js",
        ),
        Change::Data("/assets/lazy.js", "preload", Value::Bool(true)),
        Change::Data("app", "integrity", string("sha384-app")),
        Change::Data("/assets/lazy.js", "integrity", string("sha384-lazy")),
        Change::Data("/assets/app.css", "integrity", string("sha384-css")),
        Change::Data("es-module-shims", "integrity", string("sha384-polyfill")),
    ];

    let none = PhpArray::new();
    let first = assert_same_html(b"app", &none)?;
    for change in changes {
        match change {
            Change::Url(from, to) => {
                *urls.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((from, to));
            }
            Change::Data(name, key, value) => {
                import_map_generator.set_data(with(base.clone(), name, key, value));
            }
        }
        assert_ne!(first, assert_same_html(b"app", &none)?);

        *urls.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        import_map_generator.set_data(base.clone());
        assert_eq!(first, assert_same_html(b"app", &none)?);
    }
    assert_same_html(b"app", &attributes(&[("defer", Value::Bool(true))]))?;
    assert_same_html(b"app", &none)?;
    assert_same_html(b"other", &none)?;
    assert_same_html(b"app", &none)?;
    Ok(())
}

/// The recorded HTML of each configuration.
fn recorded(name: &str) -> String {
    let json: &serde_json::Value =
        php2rs_compatibility_tools::test_support::vectors!("renderer.json")
            .unwrap_or_else(|e| panic!("renderer.json: {e}"));
    json.get(name)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("renderer.json has no {name}"))
        .to_owned()
}

/// A configuration of `asset_mapper_renderer.php`.
struct Case {
    name: &'static str,
    data: PhpArray,
    packages: Option<bool>,
    polyfill: Option<&'static str>,
    script_attributes: PhpArray,
    entry_point: &'static [&'static [u8]],
    attributes: PhpArray,
}

fn case(name: &'static str, data: PhpArray, entry_point: &'static [&'static [u8]]) -> Case {
    Case {
        name,
        data,
        packages: None,
        polyfill: None,
        script_attributes: PhpArray::new(),
        entry_point,
        attributes: PhpArray::new(),
    }
}

fn basic_data() -> PhpArray {
    data(&[
        ("app", "app.js", "js", false),
        (
            "es-module-shims",
            "https://polyfillUrl.example",
            "js",
            false,
        ),
    ])
}

#[test]
fn recorded_render_output() -> TestResult {
    let cases = [
        Case {
            packages: Some(true),
            polyfill: Some("es-module-shim"),
            ..case("testBasicRender", basic_render_data(), &[b"app"])
        },
        case("testNoPolyfill", basic_data(), &[]),
        Case {
            packages: Some(false),
            polyfill: Some("es-module-shims"),
            ..case(
                "testDefaultPolyfillUsedIfNotInImportmap",
                PhpArray::new(),
                &[b"app"],
            )
        },
        Case {
            polyfill: Some("es-module-shims"),
            script_attributes: attributes(&[
                ("something", Value::Bool(true)),
                ("data-turbo-track", string("reload")),
            ]),
            ..case("testCustomScriptAttributes", basic_data(), &[])
        },
        Case {
            polyfill: Some("es-module-shims"),
            attributes: attributes(&[("nonce", string("aaaaaaaa"))]),
            ..case(
                "testPolyfillBodyIsStableAcrossRequestsWithDifferentNonces 1",
                basic_data(),
                &[],
            )
        },
        Case {
            polyfill: Some("es-module-shims"),
            attributes: attributes(&[("nonce", string("bbbbbbbb"))]),
            ..case(
                "testPolyfillBodyIsStableAcrossRequestsWithDifferentNonces 2",
                basic_data(),
                &[],
            )
        },
        case(
            "testWithEntrypoint application",
            basic_data(),
            &[b"application"],
        ),
        case(
            "testWithEntrypoint application's",
            basic_data(),
            &[b"application's"],
        ),
        case(
            "testWithEntrypoint foo bar",
            basic_data(),
            &[b"foo", b"bar"],
        ),
        case("testItAddsPreloadLinks", preload_links_data(), &[b"app"]),
        case(
            "testLoadersCanBeInlinedInSingleQuotedJavaScriptStrings",
            loaders_data(),
            &[],
        ),
        case(
            "testEmptyImportMapRendersAsJsonObject",
            PhpArray::new(),
            &[],
        ),
    ];
    for case in cases {
        let renderer = renderer(
            Generator::new(case.data),
            case.packages.map(packages),
            case.polyfill,
            case.script_attributes,
        )?;
        let html = s(&renderer.render(case.entry_point, &case.attributes)?);
        assert_eq!(html, recorded(case.name), "{}", case.name);
    }
    Ok(())
}
