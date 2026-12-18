//! `HttpFoundationExtension` loads its two type extensions, for the
//! types they extend. Upstream has no test for the class.
//!
//! Upstream: none

use symfony_form::extension::core::types::form_type;
use symfony_form::extension::http_foundation::{
    FormFlowTypeSessionDataStorageExtension, FormTypeHttpFoundationExtension,
    http_foundation_extension,
};
use symfony_form::flow::types::form_flow_type;
use symfony_form::form_extension_interface::FormExtensionInterface;

#[test]
fn has_no_type_extensions_for_other_types() {
    assert!(
        !http_foundation_extension()
            .has_type_extensions("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType")
    );
}

#[test]
fn extends_the_form_type_with_the_request_handler() {
    let extensions = http_foundation_extension()
        .get_type_extensions(form_type::CLASS)
        .expect("type extensions");
    assert!(matches!(
        extensions.as_slice(),
        [e] if (e.as_ref() as &dyn std::any::Any).is::<FormTypeHttpFoundationExtension>()
    ));
}

#[test]
fn extends_the_form_flow_type_with_the_session_data_storage() {
    let extensions = http_foundation_extension()
        .get_type_extensions(form_flow_type::CLASS)
        .expect("type extensions");
    assert!(matches!(
        extensions.as_slice(),
        [e] if (e.as_ref() as &dyn std::any::Any).is::<FormFlowTypeSessionDataStorageExtension>()
    ));
}
