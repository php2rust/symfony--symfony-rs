//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\RemoveSecretsLoaderWithoutVaultPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/RemoveSecretsLoaderWithoutVaultPassTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::RemoveSecretsLoaderWithoutVaultPass;
use php2rs_rustfony_framework_bundle::secrets::SodiumVault;
use symfony_config::resource::ResourceInterface;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior};

use super::{none, reference, register};

const DEFAULT_VAULT_DIRECTORY: &str =
    "%kernel.project_dir%/config/secrets/%kernel.runtime_environment%";
const DOTENV_VAULT: &str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\DotenvVault";

/// `setUp()` and `tearDown()`: a project directory of the test.
struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir()
            .join(format!(
                "sf_framework-bundle_secrets_{}_{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ))
            .join("sf_secrets_loader_pass_100%");
        std::fs::create_dir_all(dir.join("config")).unwrap();
        Self(dir)
    }

    fn mkdir(&self, dir: &str) {
        std::fs::create_dir_all(self.0.join(dir)).unwrap();
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }

    fn create_container(&self, vault_directory: &str) -> ContainerBuilder {
        let bag = ParameterBag::env_placeholder(&php_array![
            "kernel.project_dir" => self.path().replace('%', "%%"),
            "kernel.runtime_environment" => "%env(default:kernel.environment:APP_RUNTIME_ENV)%",
        ])
        .unwrap();
        let mut container = ContainerBuilder::with_parameter_bag(bag);
        register(&mut container, "secrets.vault", Some(SodiumVault::CLASS))
            .set_arguments(php_array![vault_directory, Value::Null, Value::Null]);
        register(
            &mut container,
            "secrets.env_var_loader",
            Some("Symfony\\Component\\DependencyInjection\\StaticEnvVarLoader"),
        )
        .set_arguments(php_array![reference("secrets.vault")])
        .add_tag("container.env_var_loader", none());
        container
    }

    fn assert_watches(&self, container: &ContainerBuilder, path: &str) {
        let expected = symfony_config::resource::FileExistenceResource::new(
            format!("{}{path}", self.path()).as_bytes(),
        );
        let expected = ResourceInterface::to_string(&expected);
        assert!(
            container
                .get_resources()
                .iter()
                .any(|resource| ResourceInterface::to_string(resource.as_ref()) == expected)
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Runs the pass; whether the loader is still there.
fn keeps_loader(container: &mut ContainerBuilder) -> bool {
    RemoveSecretsLoaderWithoutVaultPass::new()
        .process(container)
        .unwrap();
    container.has_definition("secrets.env_var_loader")
}

#[test]
fn testLoaderIsRemovedWhenTheDirectoryOfAllVaultsIsMissing() {
    let project = Project::new();
    let mut container = project.create_container(DEFAULT_VAULT_DIRECTORY);

    assert!(!keeps_loader(&mut container));
    assert!(container.has_definition("secrets.vault"));
    project.assert_watches(&container, "/config/secrets");
}

#[test]
fn testLoaderIsKeptWhenTheDirectoryOfAllVaultsExists() {
    let project = Project::new();
    project.mkdir("config/secrets");
    let mut container = project.create_container(DEFAULT_VAULT_DIRECTORY);

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenAnEnvVarStartsTheVaultDirectory() {
    let mut container = Project::new().create_container("%env(VAULT_DIR)%/secrets");

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsRemovedWhenAVaultDirectoryWithoutEnvVarsIsMissing() {
    let project = Project::new();
    project.mkdir("config/secrets");
    let mut container = project.create_container("%kernel.project_dir%/config/secrets/prod");

    assert!(!keeps_loader(&mut container));
    project.assert_watches(&container, "/config/secrets/prod");
}

#[test]
fn testLoaderIsKeptWhenAVaultDirectoryWithoutEnvVarsExists() {
    let project = Project::new();
    project.mkdir("config/secrets/prod");
    let mut container = project.create_container("%kernel.project_dir%/config/secrets/prod");

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultDirectoryIsOutsideTheProject() {
    let project = Project::new();
    let directory = format!(
        "{}/sf_secrets_loader_pass_mount/%kernel.runtime_environment%",
        std::env::temp_dir().display()
    );
    let mut container = project.create_container(&directory);

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultDirectoryIsASiblingOfTheProject() {
    let project = Project::new();
    let mut container =
        project.create_container("%kernel.project_dir%-vault/%kernel.runtime_environment%");

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultDirectoryLeavesTheProject() {
    let project = Project::new();
    let mut container = project.create_container(
        "%kernel.project_dir%/../sf_secrets_loader_pass_vault/%kernel.runtime_environment%",
    );

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultDirectoryIsRelative() {
    let project = Project::new();
    let mut container =
        project.create_container("sf_secrets_loader_pass/%kernel.runtime_environment%");

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWithoutProjectDirectory() {
    let project = Project::new();
    let directory = format!(
        "{}/config/secrets/%kernel.runtime_environment%",
        project.path().replace('%', "%%")
    );
    let mut container = project.create_container(&directory);
    container
        .get_parameter_bag_mut()
        .remove("kernel.project_dir")
        .unwrap();

    assert!(keeps_loader(&mut container));
}

#[test]
fn testEscapedPercentsInTheVaultDirectoryAreUnescaped() {
    let project = Project::new();
    project.mkdir("config/100%/secrets");
    let mut container = project
        .create_container("%kernel.project_dir%/config/100%%/secrets/%kernel.runtime_environment%");

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptForAnotherVault() {
    let project = Project::new();
    let mut container = project.create_container(DEFAULT_VAULT_DIRECTORY);
    container
        .get_definition("secrets.vault")
        .unwrap()
        .set_class(Some(DOTENV_VAULT));

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultDirectoryIsANamedArgument() {
    let project = Project::new();
    let mut container = project.create_container(DEFAULT_VAULT_DIRECTORY);
    container
        .get_definition("secrets.vault")
        .unwrap()
        .set_arguments(php_array!["$secretsDir" => format!("{}/vault", project.path())]);

    assert!(keeps_loader(&mut container));
}

#[test]
fn testLoaderIsKeptWhenTheVaultIsDecorated() {
    let project = Project::new();
    let mut container = project.create_container(DEFAULT_VAULT_DIRECTORY);
    register(&mut container, "app.vault", Some(DOTENV_VAULT))
        .set_decorated_service(Some("secrets.vault"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    assert!(keeps_loader(&mut container));
}
