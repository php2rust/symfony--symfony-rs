//! Port of the tests of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\JsonSchemaConfigDumpPassTest.php
//! that read the schemas of the bundles. The tests of the pass with
//! bundles of their own are in `symfony-dependency-injection`
//! (`tests/json_schema_config_dump_pass_test.rs`).
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/JsonSchemaConfigDumpPassTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ExtensionConfigTrees, JsonSchemaConfigDumpPass,
};
use symfony_dependency_injection::kernel::BundleClasses;
use symfony_security_bundle::SecurityBundle;
use symfony_yaml::Flags;
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

const ASSET_MAPPER_BUNDLE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperBundle";
const CACHE_BUNDLE: &str = "Symfony\\Component\\Cache\\CacheBundle";
const HTTP_CLIENT_BUNDLE: &str = "Symfony\\Component\\HttpClient\\HttpClientBundle";
const LOCK_BUNDLE: &str = "Symfony\\Component\\Lock\\LockBundle";
const MESSENGER_BUNDLE: &str = "Symfony\\Component\\Messenger\\MessengerBundle";
const RATE_LIMITER_BUNDLE: &str = "Symfony\\Component\\RateLimiter\\RateLimiterBundle";
const SEMAPHORE_BUNDLE: &str = "Symfony\\Component\\Semaphore\\SemaphoreBundle";
const SERIALIZER_BUNDLE: &str = "Symfony\\Component\\Serializer\\SerializerBundle";
const WORKFLOW_BUNDLE: &str = "Symfony\\Component\\Workflow\\WorkflowBundle";

/// The schema file that the pass writes for some bundles.
struct Schema {
    dir: PathBuf,
    file: String,
}

impl Schema {
    /// `new JsonSchemaConfigDumpPass($schemaFile, new
    /// ExtensionConfigTrees($bundles))->process($container)`.
    fn new(name: &str, bundles: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_framework-bundle_json_schema_{name}_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = format!("{}/schema.json", dir.to_string_lossy().replace('\\', "/"));

        // The deprecations of the configuration read the versions.
        symfony_config::composer::set_installed_versions(
            ["symfony/framework-bundle", "symfony/security-bundle"]
                .map(|package| (package, Some("8.2.3.0"))),
        );
        let mut registry = ClassRegistry::new();
        registry.add_class(ClassMetadata::class("Symfony\\Component\\Yaml\\Yaml"));
        let mut container = ContainerBuilder::new();
        container.set_class_registry(Arc::new(registry));
        container.set_bundle_classes(FrameworkBundle::component_bundles(
            BundleClasses::new()
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                )
                .with(SecurityBundle::CLASS, Vec::new(), || {
                    Arc::new(SecurityBundle::new())
                }),
        ));
        container.set_parameter("kernel.debug", true).unwrap();

        let bundles: PhpArray = bundles
            .iter()
            .map(|class| (Key::from(*class), Value::Array(php_array!["all" => true])))
            .collect();
        JsonSchemaConfigDumpPass::new(file.as_str(), ExtensionConfigTrees::new(bundles))
            .process(&mut container)
            .unwrap();
        Self { dir, file }
    }

    /// Whether the configuration `$yaml` is valid for the schema.
    fn accepts(&self, yaml: &str) -> bool {
        let config = symfony_yaml::parse(yaml.as_bytes(), Flags::NONE).unwrap();
        SchemaValidator::new()
            .validate(&config, &PhpString::from(self.file.as_str()), None)
            .unwrap()
            .is_empty()
    }
}

impl Drop for Schema {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn testGeneratedSchemaKeepsTheListFormOfNormalizedKeyedMaps() {
    let schema = Schema::new(
        "s_the_list_form_of_normalized_keyed_maps",
        &[FrameworkBundle::CLASS, ASSET_MAPPER_BUNDLE],
    );

    assert!(schema.accepts(
        "
framework:
    asset_mapper:
        paths:
            - assets/
"
    ));
}

#[test]
fn testGeneratedSchemaRejectsTheListFormOfPlainKeyedMaps() {
    let schema = Schema::new(
        "cts_the_list_form_of_plain_keyed_maps",
        &[SERIALIZER_BUNDLE],
    );

    assert!(!schema.accepts(
        "
serializer:
    default_context:
        - enable_max_depth
"
    ));
}

#[test]
fn testGeneratedSchemaAcceptsTheConfigOfTheRecipes() {
    let schema = Schema::new(
        "pts_the_config_of_the_recipes",
        &[FrameworkBundle::CLASS, CACHE_BUNDLE, MESSENGER_BUNDLE],
    );

    assert!(schema.accepts(
        "
messenger:
    buses:
        messenger.bus.default: []
when@prod:
    cache:
        pools:
            doctrine.result_cache_pool:
                adapter: cache.app
"
    ));
}

#[test]
fn testGeneratedSchemaAcceptsTheDocumentedPlacesAndTransitionsOfWorkflows() {
    let schema = Schema::new(
        "pts_the_documented_places_and_transition",
        &[WORKFLOW_BUNDLE],
    );

    assert!(schema.accepts(
        "
workflow:
    workflows:
        blog_publishing:
            type: workflow
            initial_marking: draft
            places: [draft, reviewed, published]
            transitions:
                to_review:
                    from: draft
                    to: reviewed
                publish:
                    from: [draft, reviewed]
                    to: published
        pull_request:
            places:
                start: ~
                review:
                    metadata:
                        description: Human review
            transitions:
                - name: submit
                  from: start
                  to: [review, { place: start, weight: 2 }]
"
    ));
}

#[test]
#[expect(clippy::too_many_lines, reason = "the YAML of the data providers")]
fn testGeneratedSchemaAcceptsTheDocumentedShapesOfRetriedHttpCodes() {
    let schema = Schema::new(
        "pts_the_documented_shapes_of_retried_htt",
        &[HTTP_CLIENT_BUNDLE],
    );

    assert!(
        schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                0: [GET, HEAD]
                429: true
                500: [GET, HEAD]
"
        ),
        "documented map"
    );
    assert!(
        schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes: [429, 500]
"
        ),
        "list of status codes"
    );
    assert!(
        schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes: ['429', '500']
"
        ),
        "list of numeric strings"
    );
    assert!(
        schema.accepts(
            "
http_client:
    scoped_clients:
        repro.client:
            base_uri: 'https://example.com'
            retry_failed:
                http_codes:
                    429: [GET, HEAD]
"
        ),
        "scoped client map from the issue"
    );
    assert!(
        !schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                429: 500
"
        ),
        "status code mapped to another status code"
    );
    assert!(
        !schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                - { code: 429, methods: [GET] }
"
        ),
        "list of code/methods objects"
    );
    assert!(
        !schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                - { code: 429, typo: GET }
"
        ),
        "typo on an explicit item"
    );
    assert!(
        !schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                - { code: 429, value: 500 }
"
        ),
        "value key on an explicit item"
    );
    assert!(
        !schema.accepts(
            "
http_client:
    default_options:
        retry_failed:
            http_codes:
                - { methods: [GET] }
"
        ),
        "list item missing the code key"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "the YAML of the data providers")]
fn testGeneratedSchemaAcceptsTheDocumentedShapesOfProfilerExcludedHttpCodes() {
    let schema = Schema::new(
        "pts_the_documented_shapes_of_profiler_ex",
        &[FrameworkBundle::CLASS],
    );

    assert!(
        schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes:
            404: ~
            400: ['^/foo', '^/bar']
            403: false
            405: true
            401: '^/baz'
            402: []
"
        ),
        "documented map"
    );
    assert!(
        schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes: 404
when@dev:
    framework:
        profiler:
            excluded_http_codes: '404'
"
        ),
        "bare status code"
    );
    assert!(
        schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes: [404, 405]
when@dev:
    framework:
        profiler:
            excluded_http_codes: ['404', '405']
"
        ),
        "list of status codes"
    );
    assert!(
        schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes: [404, '%extra_code%']
when@dev:
    framework:
        profiler:
            excluded_http_codes:
                404: '%env(PROFILER_EXCLUDED_PATTERN)%'
                400: ['%my_pattern%']
when@test:
    framework:
        profiler:
            excluded_http_codes: ~
when@prod:
    framework:
        profiler:
            excluded_http_codes: []
"
        ),
        "empty, null, and parameterized values"
    );
    assert!(
        !schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes:
            404: 500
"
        ),
        "status code mapped to another status code"
    );
    assert!(
        !schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes: [true]
"
        ),
        "list of booleans"
    );
    assert!(
        !schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes: [['^/foo']]
"
        ),
        "list of pattern lists without status codes"
    );
    assert!(
        !schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes:
            - { code: 404 }
"
        ),
        "list of objects"
    );
    assert!(
        !schema.accepts(
            "
framework:
    profiler:
        excluded_http_codes:
            404: { pattern: ['^/foo'] }
"
        ),
        "status code mapped to a non-scalar pattern"
    );
}

#[test]
fn testGeneratedSchemaAcceptsAListOfTheScalarsWrappedIntoAListByAcceptAndWrap() {
    let schema = Schema::new(
        "pts_a_list_of_the_scalars_wrapped_into_a",
        &[RATE_LIMITER_BUNDLE, SecurityBundle::CLASS],
    );

    assert!(schema.accepts(
        "
rate_limiter:
    limiters:
        login:
            policy: compound
            limiters: [ip, user]
security:
    firewalls:
        main:
            logout:
                delete_cookies: [foo, bar]
when@test:
    rate_limiter:
        login:
            policy: compound
            limiters: [ip, user]
"
    ));
}

#[test]
fn testGeneratedSchemaRejectsUnknownKeysInPlacesAndTransitionsGivenAsMaps() {
    let schema = Schema::new(
        "cts_unknown_keys_in_places_and_transitio",
        &[WORKFLOW_BUNDLE],
    );

    assert!(!schema.accepts(
        "
workflow:
    workflows:
        blog_publishing:
            places:
                draft:
                    unknown_key: { description: Draft }
"
    ));
    assert!(!schema.accepts(
        "
workflow:
    workflows:
        blog_publishing:
            transitions:
                publish:
                    form: draft
                    to: published
"
    ));
}

#[test]
fn testGeneratedSchemaAcceptsTheCollectionOfASectionGivenDirectlyUnderItsRoot() {
    let schema = Schema::new(
        "pts_the_collection_of_a_section_given_di",
        &[
            RATE_LIMITER_BUNDLE,
            LOCK_BUNDLE,
            SEMAPHORE_BUNDLE,
            WORKFLOW_BUNDLE,
        ],
    );

    assert!(schema.accepts(
        "
rate_limiter:
    builder:
        cache_pool: cache.app
    mailer:
        policy: sliding_window
        limit: 60
        interval: '1 minute'
lock:
    service_id: doctrine.dbal.default_connection
    advisory: true
semaphore:
    enabled: true
    invoice: 'redis://r2.docker'
workflow:
    blog_publishing:
        type: workflow
        marking_store:
            type: method
            property: currentPlace
        initial_marking: draft
when@test:
    lock:
        invoice: ['semaphore', 'redis://r2.docker']
        report: semaphore
"
    ));
}

#[test]
fn testGeneratedSchemaRejectsUnknownKeysNextToTheCollectionOfASection() {
    let schema = Schema::new(
        "cts_unknown_keys_next_to_the_collection_",
        &[RATE_LIMITER_BUNDLE, LOCK_BUNDLE, WORKFLOW_BUNDLE],
    );

    assert!(!schema.accepts(
        "
rate_limiter:
    limiters:
        mailer:
            policy: no_limit
    unknown:
        cache_pool: cache.app
"
    ));
    assert!(!schema.accepts(
        "
lock:
    resources:
        invoice: semaphore
    report: semaphore
"
    ));
    assert!(!schema.accepts(
        "
workflow:
    workflows:
        blog_publishing:
            initial_marking: draft
    unknown:
        initial_marking: draft
"
    ));
}
