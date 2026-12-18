//! Port of Symfony\Component\Notifier\Bridge\Esendex\EsendexOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/esendex-notifier EsendexOptions.php

symfony_notifier::array_options! {
    /// `final class EsendexOptions implements MessageOptionsInterface`.
    pub struct EsendexOptions = "Symfony\\Component\\Notifier\\Bridge\\Esendex\\EsendexOptions";
    recipient_id: |_options| None;
    /// `accountReference($accountReference)`.
    account_reference("accountreference": &str);
}
