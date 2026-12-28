//! Tests/Kernel/KernelTest.php at symfony/dependency-injection v8.2.2:
//! the test of the event dispatcher in a kernel. The other tests are in
//! symfony/dependency-injection.
//!
//! Upstream: symfony/dependency-injection Tests/Kernel/KernelTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_event_dispatcher::dependency_injection::{CallableObject, dispatcher_of};
use php2rs_rustfony_event_dispatcher::{
    Callable, Event, EventDispatcherInterface, EventObject, Throwable,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, KernelSubclass, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Result};

const RECORDING_LISTENER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\RecordingListener";

/// The listener the container created, held weakly: upstream's listener
/// puts itself in `$event->listener`.
type Called = Arc<Mutex<Option<Weak<RecordingListener>>>>;

struct RecordingListener(AtomicUsize);

impl Callable for RecordingListener {
    fn class(&self) -> &'static str {
        RECORDING_LISTENER
    }

    fn call(
        &self,
        _method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `$this->projectDir`, removed when dropped.
struct ProjectDir(PathBuf);

impl Drop for ProjectDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `EventListenerKernel`.
struct EventListenerKernel {
    project_dir: String,
    created: Called,
}

impl KernelSubclass for EventListenerKernel {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\EventListenerKernel"
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn get_build_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(format!("{}/var/build", self.project_dir))
    }

    fn bundle_classes(&self) -> &BundleClasses {
        static CLASSES: OnceLock<BundleClasses> = OnceLock::new();
        CLASSES.get_or_init(|| {
            BundleClasses::new().with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            })
        })
    }

    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        Some(php_array![SERVICES_BUNDLE => php_array!["all" => true]])
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut r = ClassRegistry::new();
        symfony_dependency_injection::container::register_classes(&mut r);
        symfony_dependency_injection::services_resetter::register_classes(&mut r);
        php2rs_rustfony_event_dispatcher::dependency_injection::register_classes(&mut r);
        let created = Arc::clone(&self.created);
        r.add_class(
            ClassMetadata::class(RECORDING_LISTENER)
                .with_method(MethodMetadata::public("__invoke").with_return_type("void"))
                .with_constructor(move |_| {
                    let listener = Arc::new(RecordingListener(AtomicUsize::new(0)));
                    *created.lock().unwrap() = Some(Arc::downgrade(&listener));
                    Ok(CallableObject::new(listener).into_value())
                }),
        );
        Some(Arc::new(r))
    }

    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        // not shared, so that only the dispatcher references the listener
        container
            .register("listener", Some(RECORDING_LISTENER))?
            .set_shared(false)
            .add_tag(
                "kernel.event_listener",
                php_array!["event" => "foo", "method" => "__invoke"],
            );
        Ok(())
    }
}

#[test]
fn testTheEventDispatcherReleasesItsListenersWhenTheKernelShutsDown() {
    let dir = std::env::temp_dir().join(format!("sf_di_kernel_listener_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project_dir = ProjectDir(dir);
    std::fs::create_dir_all(project_dir.0.join("config")).unwrap();
    std::fs::write(project_dir.0.join("config/bundles.php"), "<?php return [];").unwrap();
    let created = Called::default();

    let kernel = AbstractKernel::new(
        "test",
        false,
        EventListenerKernel {
            project_dir: project_dir.0.to_string_lossy().replace('\\', "/"),
            created: Arc::clone(&created),
        },
    )
    .unwrap();
    kernel.parent_boot().unwrap();
    let container = kernel.container().unwrap();
    let get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };

    // the dispatcher outlives the kernel, as it would in a reference cycle
    let dispatcher = get("event_dispatcher");
    dispatcher_of(&dispatcher)
        .unwrap()
        .dispatch(&mut Event::new(), Some("foo"))
        .unwrap();
    let listener = created.lock().unwrap().clone().unwrap();
    let calls = listener.upgrade().unwrap().0.load(Ordering::SeqCst);
    assert_eq!(1, calls);

    call_method(&get("services_resetter"), "reset", &[]).unwrap();
    assert!(listener.upgrade().is_some());

    kernel.parent_shutdown().unwrap();
    assert!(listener.upgrade().is_none());
}
