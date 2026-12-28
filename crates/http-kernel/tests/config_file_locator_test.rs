//! Port of Symfony\Component\HttpKernel\Tests\Config\FileLocatorTest.php.
//! The `KernelInterface` mock is a kernel that counts its
//! `locateResource()` calls and answers the one the test expects.
//!
//! Upstream: symfony/http-kernel Tests/Config/FileLocatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_http_kernel::config::FileLocator;
use symfony_config::Located;
use symfony_config::file_locator::FileLocatorInterface;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface};

/// `$this->createMock(KernelInterface::class)` with `locateResource()`
/// stubbed.
#[derive(Default)]
struct MockKernel {
    calls: AtomicUsize,
}

impl KernelInterface for MockKernel {
    fn boot(&self) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        Vec::new()
    }

    fn get_bundle(&self, name: &str) -> Result<Arc<dyn BundleInterface>> {
        Err(Error::invalid_argument(format!("no bundle {name}")))
    }

    /// `->with('@BundleName/some/path')->willReturn('/bundle-name/some/path')`.
    fn locate_resource(&self, name: &str) -> Result<String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!("@BundleName/some/path", name);
        Ok("/bundle-name/some/path".to_owned())
    }

    fn get_environment(&self) -> String {
        String::new()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> Result<Arc<dyn ContainerInterface>> {
        Err(Error::logic("no container"))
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

#[test]
fn testLocate() {
    let kernel = Arc::new(MockKernel::default());
    let locator = FileLocator::new(kernel.clone());
    assert_eq!(
        Located::Path(b"/bundle-name/some/path".to_vec()),
        locator
            .locate(b"@BundleName/some/path", None, true)
            .unwrap()
    );
    // ->expects($this->atLeastOnce())
    assert!(kernel.calls.load(Ordering::SeqCst) >= 1);

    // ->expects($this->never())->method('locateResource')
    let calls = kernel.calls.load(Ordering::SeqCst);
    // $this->expectException(\LogicException::class)
    let e = locator.locate(b"/some/path", None, true).unwrap_err();
    assert!(e.class().is_logic());
    assert_eq!(calls, kernel.calls.load(Ordering::SeqCst));
}
