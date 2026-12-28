//! Port of Symfony\Component\Notifier\Bridge\Matrix\MatrixOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/matrix-notifier MatrixOptions.php

symfony_notifier::array_options! {
    /// `final class MatrixOptions implements MessageOptionsInterface`.
    pub struct MatrixOptions = "Symfony\\Component\\Notifier\\Bridge\\Matrix\\MatrixOptions";
    recipient_id: |options| match options.get(&::php2rs_compatibility_tools::value::Key::from("recipient_id")) {
        None | Some(::php2rs_compatibility_tools::value::Value::Null) => None,
        Some(id) => Some(symfony_notifier::transport::http_support::text(id)),
    };
}
