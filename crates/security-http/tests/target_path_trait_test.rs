//! Port of `Tests/Util/TargetPathTraitTest.php`.
//!
//! Upstream: symfony/security-http Tests/Util/TargetPathTraitTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::util::target_path_trait::{
    get_target_path, remove_target_path, save_target_path,
};
use symfony_http_foundation::session::session_interface::SessionInterface;

use crate::common::RecordingSession;

#[test]
fn testSetTargetPath() {
    let session = RecordingSession::new();
    session.calls.lock().unwrap().clear();

    save_target_path(&*session, "firewall_name", "/foo").unwrap();

    let calls = session.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!("set", calls[0].0);
    assert_eq!("_security.firewall_name.target_path", calls[0].1);
    assert!(calls[0].2.identical(&Value::from("/foo")));
}

#[test]
fn testGetTargetPath() {
    let session = RecordingSession::new();
    session
        .set("_security.cool_firewall.target_path", Value::from("/bar"))
        .unwrap();
    session.calls.lock().unwrap().clear();

    let actual_uri = get_target_path(&*session, "cool_firewall").unwrap();

    assert_eq!(Some(Value::from("/bar")), actual_uri);
    let calls = session.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!("get", calls[0].0);
    assert_eq!("_security.cool_firewall.target_path", calls[0].1);
}

#[test]
fn testRemoveTargetPath() {
    let session = RecordingSession::new();
    session.calls.lock().unwrap().clear();

    remove_target_path(&*session, "best_firewall").unwrap();

    let calls = session.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!("remove", calls[0].0);
    assert_eq!("_security.best_firewall.target_path", calls[0].1);
}
