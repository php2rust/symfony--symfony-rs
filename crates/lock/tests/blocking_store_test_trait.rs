//! `BlockingStoreTestTrait::testBlockingLocks`.
//!
//! Upstream forks a child process and passes `SIGHUP` between the two;
//! here the child is a thread and the signals are channel messages. A
//! `flock()` lock belongs to the open file, not to the process, so a
//! second open file in the same process conflicts exactly as one in a
//! child process does.
//!
//! Upstream: symfony/lock Tests/Store/BlockingStoreTestTrait.php

use std::sync::mpsc;
use std::thread;

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::BlockingStoreInterface;

const METHOD: &str =
    "Symfony\\Component\\Lock\\Tests\\Store\\BlockingStoreTestTrait::testBlockingLocks";

/// `testBlockingLocks`, with `get_store` as `$this->getStore()`.
pub fn blocking_locks<S, F>(get_store: F)
where
    S: BlockingStoreInterface + 'static,
    F: Fn() -> S + Send + Sync + 'static,
{
    // Amount of microseconds we should wait without slowing things down too much.
    let clock_delay = 50_000;
    let key = Key::new(METHOD);
    let (to_parent, from_child) = mpsc::channel::<()>();
    let (to_child, from_parent) = mpsc::channel::<()>();

    let get_store = &get_store;
    thread::scope(|scope| {
        let child = scope.spawn(move || {
            let run = || -> php2rs_rustfony_lock::exception::Result<()> {
                let store = get_store();
                // The child's own key on the resource (the child process
                // has its own copy of the key).
                let key = Key::new(METHOD);
                store.save(&key)?;
                // Send the ready signal to the parent.
                let _ = to_parent.send(());
                // Wait for the parent to be ready.
                let _ = from_parent.recv();
                // Wait ClockDelay to let parent assert to finish.
                php2rs_rustfony_lock::php::usleep(clock_delay);
                store.delete(&key)?;
                Ok(())
            };
            let status = run();
            if status.is_err() {
                let _ = to_parent.send(());
            }
            status
        });

        // Wait the start of the child.
        from_child.recv().unwrap();
        let store = get_store();
        // This call should fail given the lock should already be acquired by the child.
        let result = store.save(&key);
        // Send the ready signal to the child.
        let _ = to_child.send(());
        let e = result.expect_err("The store saves a locked key.");
        assert!(e.is_conflicted(), "{e:?}");

        // This call should be blocked by the child #1.
        store.wait_and_save(&key).unwrap();
        assert!(store.exists(&key).unwrap());
        store.delete(&key).unwrap();

        // Now, assert the child process worked well.
        let status = child.join().unwrap();
        assert!(
            status.is_ok(),
            "The child process couldn't lock the resource: {status:?}"
        );
    });
}
