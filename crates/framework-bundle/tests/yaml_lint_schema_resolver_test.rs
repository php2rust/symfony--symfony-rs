//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\YamlLintSchemaResolverTest.php.
//! Each test has its own project directory (the tests run at the same
//! time). The components' schemas are compiled in, so
//! `assertFileExists($schema)` is that the crate has the schema's
//! contents.
//!
//! Upstream: symfony/framework-bundle Tests/Command/YamlLintSchemaResolverTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::path::realpath;
use php2rs_rustfony_framework_bundle::command::yaml_lint_schema_resolver::YamlLintSchemaResolver;
use rstest::{fixture, rstest};
use symfony_yaml::schema::{NONE, SchemaResolverInterface, embedded};

/// `setUp()` / `tearDown()`.
struct Project {
    project_dir: String,
    config_dir: String,
}

impl Project {
    /// `touch($this->configDir.'/schema.json')`.
    fn touch_schema(&self) {
        std::fs::write(format!("{}/schema.json", self.config_dir), "").unwrap();
    }

    /// `new YamlLintSchemaResolver($this->configDir)`.
    fn resolver(&self) -> YamlLintSchemaResolver {
        YamlLintSchemaResolver::new(Some(&self.config_dir), None)
    }

    /// The resolver around a stub whose `resolve()` returns `$location`.
    fn decorating(&self, location: Option<&'static str>) -> YamlLintSchemaResolver {
        YamlLintSchemaResolver::new(Some(&self.config_dir), Some(Arc::new(Stub(location))))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.project_dir);
    }
}

/// `$this->createStub(SchemaResolverInterface::class)`.
struct Stub(Option<&'static str>);

impl SchemaResolverInterface for Stub {
    fn resolve(&self, _: &[u8], _: Option<&PhpString>) -> Option<PhpString> {
        self.0.map(PhpString::from)
    }
}

#[fixture]
fn project() -> Project {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "yaml-lint-schema-resolver-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(dir.join("config/packages")).unwrap();
    // Canonicalize, since the resolver compares the file with the resolved config directory.
    let project_dir = realpath(dir.to_string_lossy().as_bytes()).unwrap();
    let project_dir = String::from_utf8(project_dir).unwrap();
    Project {
        config_dir: format!("{project_dir}/config"),
        project_dir,
    }
}

/// `$resolver->resolve($content, $file)`.
fn resolve(resolver: &YamlLintSchemaResolver, content: &str, file: &str) -> Option<String> {
    resolver
        .resolve(content.as_bytes(), Some(&PhpString::from(file)))
        .map(|schema| schema.to_string_lossy().into_owned())
}

/// `basename($path)`.
fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[rstest]
fn testStdinHasNoSchema(project: Project) {
    assert_eq!(None, project.resolver().resolve(b"", None));
}

#[rstest]
fn testTheDecoratedResolverComesFirst(project: Project) {
    let resolver = project.decorating(Some("/from-the-document.json"));

    // A file that would otherwise resolve to the routing schema.
    assert_eq!(
        Some("/from-the-document.json".to_owned()),
        resolve(
            &resolver,
            "# $schema: /from-the-document.json",
            &format!("{}/config/routes.yaml", project.project_dir)
        )
    );
}

#[rstest]
fn testTheDecoratedResolverCanTurnTheValidationOff(project: Project) {
    let resolver = project.decorating(Some(NONE));

    assert_eq!(
        Some(NONE.to_owned()),
        resolve(
            &resolver,
            "# $schema: none",
            &format!("{}/config/routes.yaml", project.project_dir)
        )
    );
}

#[rstest]
fn testConventionsApplyWhenTheDecoratedResolverFindsNothing(project: Project) {
    let resolver = project.decorating(None);

    let schema = resolve(
        &resolver,
        "version: 8",
        &format!("{}/config/routes.yaml", project.project_dir),
    )
    .unwrap();
    assert_eq!("routing.schema.json", basename(&schema));
}

#[rstest]
#[case::routes("config/routes.yaml", "routing.schema.json")]
#[case::routes_in_a_subdirectory("config/routes/app.yaml", "routing.schema.json")]
#[case::services("config/services.yaml", "services.schema.json")]
#[case::services_per_environment("config/services_test.yaml", "services.schema.json")]
#[case::serializer("config/serializer/app.yaml", "serialization.schema.json")]
#[case::validator("config/validator/app.yaml", "validation.schema.json")]
#[case::the_yml_extension("config/routes.yml", "routing.schema.json")]
#[case::services_with_the_yml_extension("config/services_test.yml", "services.schema.json")]
fn testWellKnownFilesUseTheComponentSchema(
    project: Project,
    #[case] relative_path: &str,
    #[case] schema_file: &str,
) {
    let schema = resolve(
        &project.resolver(),
        "",
        &format!("{}/{relative_path}", project.project_dir),
    )
    .unwrap_or_else(|| panic!("\"{relative_path}\" resolves to a schema."));

    assert_eq!(schema_file, basename(&schema));
    assert!(embedded::contents(schema.as_bytes()).is_some());
}

#[rstest]
#[case::an_arbitrary_file("translations/messages.en.yaml")]
#[case::another_extension("config/routes.xml")]
#[case::a_file_outside_the_config_directory("src/routes.yaml")]
#[case::a_subdirectory_of_config("config/other/app.yaml")]
// "config/services_test.yaml" matches, but the pattern must not cross directories.
#[case::a_nested_services_file("config/services/app.yaml")]
fn testUnknownFilesHaveNoSchema(project: Project, #[case] relative_path: &str) {
    assert_eq!(
        None,
        resolve(
            &project.resolver(),
            "",
            &format!("{}/{relative_path}", project.project_dir)
        )
    );
}

#[rstest]
fn testWindowsPathsAreNormalized(project: Project) {
    let schema = resolve(&project.resolver(), "", "C:\\project\\config\\routes.yaml").unwrap();

    assert_eq!("routing.schema.json", basename(&schema));
}

#[rstest]
fn testPackageConfigUsesTheGeneratedSchema(project: Project) {
    project.touch_schema();

    let resolver = project.resolver();

    for file in ["framework.yaml", "dev/monolog.yaml", "twig.yml"] {
        assert_eq!(
            Some(format!("{}/schema.json", project.config_dir)),
            resolve(
                &resolver,
                "",
                &format!("{}/packages/{file}", project.config_dir)
            )
        );
    }
}

#[rstest]
fn testPackageConfigHasNoSchemaWithoutTheGeneratedFile(project: Project) {
    assert_eq!(
        None,
        resolve(
            &project.resolver(),
            "",
            &format!("{}/packages/framework.yaml", project.config_dir)
        )
    );
}

#[rstest]
fn testTheGeneratedSchemaOnlyAppliesToPackageConfig(project: Project) {
    project.touch_schema();

    let resolver = project.resolver();

    for file in [
        format!("{}/packages.yaml", project.config_dir),
        format!("{}/other.yaml", project.project_dir),
        // A packages directory of another project, or of a bundle, is not described by this schema.
        "/elsewhere/config/packages/framework.yaml".to_owned(),
        // A file explicitly passed to the command may have any extension.
        format!("{}/packages/framework.xml", project.config_dir),
    ] {
        assert_eq!(None, resolve(&resolver, "", &file), "{file}");
    }
}
