//! Upstream: symfony/lock Tests/Store/FlockStoreRemoveOnReleaseTest.php
//!
//! The waiting processes of `Fixtures/flock_waiter.php` are threads: a
//! `flock()` lock belongs to the open file, so the conflicts are the same.

use std::fs::{self, OpenOptions};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingStoreInterface as _, PersistingStoreInterface as _, SharedLockStoreInterface as _,
};
use php2rs_rustfony_lock::store::FlockStore;
use php2rs_rustfony_lock::{Key, php};

use crate::support::method;
use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking,
    shared_lock_store_test_trait as shared, unserializable_test_trait as unserializable,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\FlockStoreRemoveOnReleaseTest";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\FlockStoreRemoveOnReleaseTest", name)
}

fn get_store() -> FlockStore {
    FlockStore::new(None).unwrap().with_remove_on_release(true)
}

/// `$this->lockPath`, removed by `tearDown()`.
struct LockPath(String);

impl LockPath {
    /// `setUp()`.
    fn new() -> Self {
        Self(format!(
            "{}/{}",
            php::sys_get_temp_dir(),
            crate::abstract_redis_store_test_case::uniqid("sf-flock-")
        ))
    }

    /// `new FlockStore($this->lockPath, true)`.
    fn store(&self) -> FlockStore {
        FlockStore::new(Some(&self.0))
            .unwrap()
            .with_remove_on_release(true)
    }

    /// `glob($this->lockPath.'/*.lock')`.
    fn lock_files(&self) -> Vec<String> {
        fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().path().to_string_lossy().into_owned())
            .filter(|path| path.rsplit('.').next() == Some("lock"))
            .collect()
    }
}

impl Drop for LockPath {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn testSave() {
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    base::delete_isolated(&get_store(), CLASS);
}

/// In a directory of its own: `FlockStoreTest` uses the same key in the
/// system's temporary directory, with the other setting.
#[test]
fn testBlockingLocks() {
    let path = LockPath::new();
    let dir = path.0.clone();
    blocking::blocking_locks(move || {
        FlockStore::new(Some(&dir))
            .unwrap()
            .with_remove_on_release(true)
    });
}

#[test]
fn testSharedLockReadFirst() {
    shared::shared_lock_read_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    shared::shared_lock_write_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    shared::shared_lock_release_read_lock_first_write_second_read_third(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    shared::shared_lock_promote(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    shared::shared_lock_promote_allowed(&get_store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    shared::shared_lock_demote(&get_store(), CLASS);
}

/// In a directory of its own, as `testBlockingLocks`.
#[test]
fn testUnserializableKey() {
    unserializable::unserializable_key(&LockPath::new().store());
}

#[test]
fn testLockFileIsRemovedOnRelease() {
    let path = LockPath::new();
    let key = Key::new(test_method("testLockFileIsRemovedOnRelease"));

    let store = FlockStore::new(Some(&path.0)).unwrap();
    store.save(&key).unwrap();
    store.delete(&key).unwrap();
    assert_eq!(1, path.lock_files().len());

    let store = path.store();
    store.save(&key).unwrap();
    assert_eq!(1, path.lock_files().len());
    store.delete(&key).unwrap();
    assert_eq!(path.lock_files(), [] as [std::string::String; 0]);
}

#[test]
fn testSharedLockFileIsKeptOnRelease() {
    let path = LockPath::new();
    let store = path.store();
    let key = Key::new(test_method("testSharedLockFileIsKeptOnRelease"));

    store.save_read(&key).unwrap();
    store.delete(&key).unwrap();
    assert_eq!(
        1,
        path.lock_files().len(),
        "The file of a shared lock is kept so that other readers do not keep holding a removed file."
    );
}

#[test]
fn testWaitingProcessLocksTheNewFileWhenTheLockFileIsRemoved() {
    let path = LockPath::new();
    let store = path.store();
    let key = Key::new(test_method(
        "testWaitingProcessLocksTheNewFileWhenTheLockFileIsRemoved",
    ));
    store.save(&key).unwrap();

    let waiter = start_waiters(&path, &key, 1).remove(0);
    store.delete(&key).unwrap();

    waiter.assert_acquires_the_lock(&store, &key);
}

#[test]
fn testWaitingProcessLocksTheNewFileWhenTheLockFileIsRenamed() {
    let path = LockPath::new();
    let store = path.store();
    let key = Key::new(test_method(
        "testWaitingProcessLocksTheNewFileWhenTheLockFileIsRenamed",
    ));
    store.save(&key).unwrap();
    let file = path.lock_files().remove(0);

    let waiter = start_waiters(&path, &key, 1).remove(0);
    // NFS renames a removed file that is still open instead of unlinking it, so its link count stays at 1
    fs::rename(&file, format!("{file}.nfs123")).unwrap();
    store.delete(&key).unwrap();

    waiter.assert_acquires_the_lock(&store, &key);
}

/// Upstream skips the test on Windows (it does not deny reading a file
/// through its permissions) and for root.
#[cfg(unix)]
#[test]
fn testWaitingProcessWaitsForTheLockFileToBeOpenable() {
    use std::os::unix::fs::PermissionsExt as _;

    let path = LockPath::new();
    let key = Key::new(test_method(
        "testWaitingProcessWaitsForTheLockFileToBeOpenable",
    ));
    let store = FlockStore::new(Some(&path.0)).unwrap();
    store.save(&key).unwrap();
    store.delete(&key).unwrap();
    let file = path.lock_files().remove(0);

    // Stands for a removed file that another process still holds open on Windows, which cannot be opened either
    fs::set_permissions(&file, fs::Permissions::from_mode(0o0)).unwrap();
    if fs::File::open(&file).is_ok() {
        // markTestSkipped('The permissions of a file do not apply to root.')
        return;
    }
    let waiter = start_waiters(&path, &key, 1).remove(0);
    php::usleep(500_000);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).unwrap();

    waiter.assert_acquires_the_lock(&path.store(), &key);
}

#[test]
fn testWaitingProcessesLockTheNewFilesInTurnWhenTheLockFileIsRemoved() {
    let path = LockPath::new();
    let store = path.store();
    let key = Key::new(test_method(
        "testWaitingProcessesLockTheNewFilesInTurnWhenTheLockFileIsRemoved",
    ));

    // The processes race for the removed file, so several rounds make a failure more likely to show up
    for _round in 0..3 {
        store.save(&key).unwrap();

        let mut waiters = start_waiters(&path, &key, 2);
        store.delete(&key).unwrap();

        while !waiters.is_empty() {
            let acquired = wait_for_one(&mut waiters);
            assert_eq!(
                1,
                acquired.len(),
                "Exactly one waiting process acquires the lock."
            );

            waiters
                .remove(acquired[0])
                .assert_acquires_the_lock(&store, &key);
        }
    }
}

/// `stream_select($read, $write, $except, 10)`: the waiters whose next
/// message arrived, which they keep.
fn wait_for_one(waiters: &mut [Waiter]) -> Vec<usize> {
    for _ in 0..10_000 {
        let ready: Vec<usize> = waiters
            .iter_mut()
            .enumerate()
            .filter_map(|(i, waiter)| waiter.has_output().then_some(i))
            .collect();
        if !ready.is_empty() {
            return ready;
        }
        php::usleep(1_000);
    }
    Vec::new()
}

/// A thread that runs `Fixtures/flock_waiter.php`, its input and output.
struct Waiter {
    thread: JoinHandle<()>,
    input: Sender<()>,
    output: Receiver<&'static str>,
    peeked: Option<&'static str>,
}

impl Waiter {
    fn start(lock_path: String, resource: String) -> Self {
        let (input, commands) = mpsc::channel();
        let (echo, output) = mpsc::channel();
        let thread = thread::spawn(move || {
            let store = FlockStore::new(Some(&lock_path))
                .unwrap()
                .with_remove_on_release(true);
            let key = Key::new(resource);

            echo.send("waiting").unwrap();
            store.wait_and_save(&key).unwrap();

            // Creating this file fails when another process holds the lock at the same time
            let owner = format!("{lock_path}/owner");
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&owner)
                .expect("Another process holds the lock.");
            echo.send("acquired").unwrap();

            commands.recv().unwrap();

            fs::remove_file(&owner).unwrap();
            store.delete(&key).unwrap();
            echo.send("released").unwrap();
        });
        Self {
            thread,
            input,
            output,
            peeked: None,
        }
    }

    fn has_output(&mut self) -> bool {
        if self.peeked.is_none() {
            self.peeked = self.output.try_recv().ok();
        }
        self.peeked.is_some()
    }

    /// `fgets($output)`, with the time limit of 10 seconds.
    fn read(&mut self) -> Result<&'static str, RecvTimeoutError> {
        match self.peeked.take() {
            Some(line) => Ok(line),
            None => self.output.recv_timeout(Duration::from_secs(10)),
        }
    }

    /// `assertWaiterAcquiresTheLock($waiter, $store, $key)`.
    fn assert_acquires_the_lock(mut self, store: &FlockStore, key: &Key) {
        assert_eq!(Ok("acquired"), self.read());

        let e = store
            .save(key)
            .expect_err("The store saved a key locked by another process.");
        assert!(e.is_conflicted(), "{e:?}");

        self.input.send(()).unwrap();
        assert_eq!(Ok("released"), self.read());
        self.thread.join().unwrap();
    }
}

/// `startWaiters($key, $count)`.
fn start_waiters(path: &LockPath, key: &Key, count: usize) -> Vec<Waiter> {
    let mut waiters: Vec<Waiter> = (0..count)
        .map(|_| Waiter::start(path.0.clone(), key.resource().to_owned()))
        .collect();

    for waiter in &mut waiters {
        assert_eq!(Ok("waiting"), waiter.read());
    }

    // Gives the waiting processes time to block on the lock file
    php::usleep(100_000);

    waiters
}
