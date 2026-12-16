//! Port of Tests/NodeVisitor/ScopeTest.php.
//!
//! Upstream: symfony/twig-bridge Tests/NodeVisitor/ScopeTest.php

use symfony_twig_bridge::extension::translation_extension::definition::Scope;

#[test]
fn testScopeInitiation() {
    let scope: Scope<String> = Scope::new(None);
    let _ = scope.enter();
    assert_eq!(None, scope.get("test", None));
}
