//! `TwigBundle`'s `lint:twig`, replayed from `tests/data/lint_command.json`
//! (`oracle/recorders/twig_bundle_lint_command.php`, `scripts/record.sh
//! twig-bundle-lint-command`): its help, a bundle path located by
//! `FrameworkBundle`'s console application's kernel, and the error without
//! an application. Upstream has no test for the class.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_twig_bundle::command::LintCommand;
use serde_json::Value as Json;
use symfony_console::command::command::Command;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::{Error, Result as DiResult};
use symfony_framework_bundle::console::Application;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::KernelInterface;
use symfony_twig_bridge::service::{EnvironmentObject, FilesystemLoaderObject};

fn data() -> Json {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/lint_command.json"
    ))
    .expect("tests/data/lint_command.json");
    serde_json::from_str(&text).expect("JSON")
}

/// A kernel whose `locateResource('@AppBundle/views')` returns `dir`.
struct BundleKernel {
    container: Arc<dyn ContainerInterface>,
    dir: String,
    located: Mutex<Vec<String>>,
}

impl HttpKernelInterface for BundleKernel {
    fn handle(
        &self,
        _: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, symfony_http_kernel::exception::Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

impl BaseKernel for BundleKernel {
    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        Vec::new()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        Err(Error::invalid_argument(format!("no bundle {name}")))
    }

    fn locate_resource(&self, name: &str) -> DiResult<String> {
        self.located.lock().expect("located").push(name.to_owned());
        if name == "@AppBundle/views" {
            Ok(self.dir.clone())
        } else {
            Err(Error::invalid_argument(format!("no {name}")))
        }
    }

    fn get_environment(&self) -> String {
        "test".to_owned()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> DiResult<Arc<dyn ContainerInterface>> {
        Ok(Arc::clone(&self.container))
    }

    fn get_start_time(&self) -> f64 {
        0.0
    }

    fn get_project_dir(&self) -> String {
        String::new()
    }

    fn get_cache_dir(&self) -> String {
        String::new()
    }

    fn get_build_dir(&self) -> String {
        String::new()
    }

    fn get_share_dir(&self) -> Option<String> {
        None
    }

    fn get_log_dir(&self) -> Option<String> {
        None
    }
}

impl KernelInterface for BundleKernel {
    fn register_bundles(&self) -> DiResult<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_charset(&self) -> String {
        "UTF-8".to_owned()
    }
}

/// `new LintCommand(new Environment(new FilesystemLoader()))`.
fn command() -> Command {
    let loader = FilesystemLoaderObject::new(Vec::new(), None).expect("loader");
    let twig = EnvironmentObject::new(Value::Object(Arc::new(loader)), PhpArray::new());
    LintCommand::command(twig, None).expect("command")
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

fn filename() -> PhpArray {
    let mut input = PhpArray::new();
    input.insert(
        "filename",
        Value::Array(PhpArray::list([Value::from("@AppBundle/views")])),
    );
    input
}

/// A directory with one valid template, removed on drop.
struct Templates(PathBuf);

impl Drop for Templates {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn the_help_tells_how_to_lint_a_bundle() {
    assert_eq!(data()["help"].as_str().expect("help"), command().get_help());
}

#[test]
fn a_bundle_path_is_located_by_the_kernel() {
    let dir = std::env::temp_dir().join(format!("twig_bundle_lint_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let templates = Templates(dir);
    std::fs::write(templates.0.join("index.html.twig"), "{{ foo }}").expect("template");
    let kernel = Arc::new(BundleKernel {
        container: Container::new(None),
        dir: templates.0.to_string_lossy().into_owned(),
        located: Mutex::new(Vec::new()),
    });
    let application =
        Application::new(Arc::clone(&kernel) as Arc<dyn KernelInterface>).expect("application");
    // `$command->setApplication(new Application($kernel))`.
    let mut command = command();
    command.set_application(Some(application.handle().clone()));
    let mut tester = CommandTester::new(command);

    let status = tester.execute(filename(), undecorated()).expect("execute");

    let expected = data();
    assert_eq!(
        (
            expected["status"].as_i64().expect("status"),
            expected["display"].as_str().expect("display").to_owned(),
            vec!["@AppBundle/views".to_owned()],
        ),
        (
            status,
            tester.get_display(true).expect("display"),
            kernel.located.lock().expect("located").clone(),
        )
    );
}

#[test]
fn a_bundle_path_without_an_application_throws() {
    let mut tester = CommandTester::new(command());

    let error = tester
        .execute(filename(), undecorated())
        .expect_err("no application");

    let expected = &data()["no_application"];
    assert_eq!(
        (
            expected[0].as_str().expect("class"),
            expected[1].as_str().expect("message")
        ),
        (error.class(), error.message())
    );
}
