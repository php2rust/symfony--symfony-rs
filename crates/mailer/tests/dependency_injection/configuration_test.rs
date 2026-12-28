//! Port of Tests/DependencyInjection/ConfigurationTest.php.
//!
//! PHP's `openssl` extension is taken as loaded, so upstream's
//! `testSmimeEncrypterCipherIsNotValidatedWithoutOpenssl`, which skips
//! itself then, has no port.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_mailer::bundle::MailerBundle;
use symfony_bundle_test::{assert_invalid_configuration, process as process_bundle};
use symfony_dependency_injection::bundle_support::{config, tree};

const OPENSSL_CIPHER_RC2_40: i64 = 0;
const OPENSSL_CIPHER_AES_256_CBC: i64 = 7;

fn try_process(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    process_bundle(MailerBundle, "mailer", vec![Value::Array(config)])
}

fn process(config: PhpArray) -> PhpArray {
    try_process(config).expect("a configuration")
}

fn try_process_smime_encrypter(
    mut smime_encrypter: PhpArray,
) -> Result<PhpArray, symfony_config::Error> {
    smime_encrypter.union(&php_array!["repository" => "my_certificate_repository"]);
    try_process(php_array![
        "dsn" => "null://null",
        "smime_encrypter" => smime_encrypter,
    ])
}

/// `$config['smime_encrypter']['cipher']`.
fn cipher(cipher: impl Into<Value>) -> Value {
    let config = try_process_smime_encrypter(php_array!["cipher" => cipher.into()])
        .expect("a configuration");
    config::at(config::get(&config, "smime_encrypter"), "cipher").clone()
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        php_array![
            "enabled" => true,
            "message_bus" => Value::Null,
            "dsn" => Value::Null,
            "transports" => PhpArray::new(),
            "headers" => PhpArray::new(),
            "tracking" => php_array!["opens" => Value::Null, "clicks" => Value::Null],
            "dkim_signer" => php_array![
                "enabled" => false,
                "key" => "",
                "domain" => "",
                "select" => "",
                "passphrase" => "",
                "options" => PhpArray::new(),
            ],
            "smime_signer" => php_array![
                "enabled" => false,
                "key" => "",
                "certificate" => "",
                "passphrase" => Value::Null,
                "extra_certificates" => Value::Null,
                "sign_options" => Value::Null,
            ],
            "smime_encrypter" => php_array![
                "enabled" => false,
                "repository" => "",
                "certificates" => PhpArray::new(),
                "on_missing_certificate" => "send_unencrypted",
                "encrypt_for_sender" => false,
                "cipher" => Value::Null,
            ],
            "pgp_signer" => php_array![
                "enabled" => false,
                "secret_key" => "",
                "public_key" => Value::Null,
                "passphrase" => Value::Null,
                "binary" => "gpg",
                "digest_algorithm" => "SHA512",
            ],
            "pgp_encrypter" => php_array![
                "enabled" => false,
                "repository" => "",
                "keys" => PhpArray::new(),
                "binary" => "gpg",
                "cipher_algorithm" => "AES256",
                "timeout" => 60.0,
                "hide_recipients" => false,
                "on_missing_key" => "fail",
                "encrypt_for_sender" => false,
            ],
        ],
        process(PhpArray::new())
    );
}

#[test]
fn testATransportCanBeGivenAsAString() {
    let config = process(php_array!["transports" => php_array!["main" => "smtp://example.com"]]);

    assert_eq!(
        &Value::Array(php_array![
            "main" => php_array![
                "dsn" => "smtp://example.com",
                "rate_limiter" => Value::Null,
            ],
        ]),
        config::get(&config, "transports")
    );
}

#[test]
fn testDsnAndTransportsCannotBeUsedTogether() {
    assert_invalid_configuration(
        "\"dsn\" and \"transports\" cannot be used together.",
        try_process(php_array![
            "dsn" => "smtp://example.com",
            "transports" => php_array!["main" => "smtp://example.org"],
        ]),
    );
}

#[test]
fn testTheSmimeEncrypterNeedsARepositoryOrCertificates() {
    assert_invalid_configuration(
        "You must configure either \"smime_encrypter.repository\" or \"smime_encrypter.certificates\".",
        try_process(php_array!["smime_encrypter" => php_array!["enabled" => true]]),
    );
}

#[test]
fn testTheSmimeEncrypterRejectsBothARepositoryAndCertificates() {
    assert_invalid_configuration(
        "You cannot use both \"smime_encrypter.repository\" and \"smime_encrypter.certificates\" at the same time.",
        try_process(php_array![
            "smime_encrypter" => php_array![
                "repository" => "my_repository",
                "certificates" => php_array!["r@example.com" => "/r.crt"],
            ],
        ]),
    );
}

#[test]
fn testTheSmimeEncrypterKeepsTheCertificateAddressesAsConfigured() {
    let certificates = php_array![
        "jean-luc@example.org" => "/jean-luc.crt",
        "bob@my-company.example" => "/bob.crt",
    ];

    let config = process(
        php_array!["smime_encrypter" => php_array!["certificates" => certificates.clone()]],
    );

    assert_eq!(
        &Value::Array(certificates),
        config::at(config::get(&config, "smime_encrypter"), "certificates")
    );
}

#[test]
fn testThePgpEncrypterKeepsTheKeyAddressesAsConfigured() {
    let keys = php_array![
        "jean-luc@example.org" => "/jean-luc.asc",
        "bob@my-company.example" => "/bob.asc",
    ];

    let config = process(php_array!["pgp_encrypter" => php_array!["keys" => keys.clone()]]);

    assert_eq!(
        &Value::Array(keys),
        config::at(config::get(&config, "pgp_encrypter"), "keys")
    );
}

#[test]
fn testThePgpSignerNeedsASecretKey() {
    assert_invalid_configuration(
        "You must configure \"pgp_signer.secret_key\".",
        try_process(php_array!["pgp_signer" => php_array!["enabled" => true]]),
    );
}

#[test]
fn testThePgpEncrypterNeedsARepositoryOrKeys() {
    assert_invalid_configuration(
        "You must configure either \"pgp_encrypter.repository\" or \"pgp_encrypter.keys\".",
        try_process(php_array!["pgp_encrypter" => php_array!["enabled" => true]]),
    );
}

#[test]
fn testSmimeEncrypterCipherAsConstantName() {
    assert_eq!(
        Value::Int(OPENSSL_CIPHER_AES_256_CBC),
        cipher("AES_256_CBC")
    );
    assert_eq!(Value::Int(OPENSSL_CIPHER_RC2_40), cipher("RC2_40"));
}

#[test]
fn testSmimeEncrypterCipherAsConstantValue() {
    assert_eq!(
        Value::Int(OPENSSL_CIPHER_AES_256_CBC),
        cipher(OPENSSL_CIPHER_AES_256_CBC)
    );
    assert_eq!(
        Value::Int(OPENSSL_CIPHER_RC2_40),
        cipher(OPENSSL_CIPHER_RC2_40)
    );
}

#[test]
fn testSmimeEncrypterCipherDefaultsToNull() {
    let config = try_process_smime_encrypter(PhpArray::new()).expect("a configuration");

    let smime_encrypter = config::get(&config, "smime_encrypter");
    assert_eq!(Some(&Value::Null), tree::get(smime_encrypter, "cipher"));
}

#[test]
fn testSmimeEncrypterCipherAsInvalidConstantName() {
    let error = try_process_smime_encrypter(php_array!["cipher" => "NOT_A_CIPHER"])
        .expect_err("the cipher does not exist");

    let error = symfony_dependency_injection::loader::from_config_error(&error);
    assert!(
        error.instance_of("InvalidArgumentException"),
        "{}",
        error.class()
    );
    assert!(
        error
            .message()
            .contains("\"NOT_A_CIPHER\" is not a valid OPENSSL cipher."),
        "{}",
        error.message()
    );
}

#[test]
fn testSmimeEncrypterCipherAsInvalidConstantValue() {
    assert_invalid_configuration(
        "Invalid configuration for path \"mailer.smime_encrypter.cipher\": You must provide a valid cipher.",
        try_process_smime_encrypter(php_array!["cipher" => 123_456]),
    );
}

#[test]
fn testTransportNamesWithDashesAreNotNormalized() {
    let config = process(php_array![
        "transports" => php_array!["my-transport" => "null://null"],
    ]);

    let transports = config::get(&config, "transports")
        .as_array()
        .expect("an array");
    assert!(transports.keys().eq([&Key::from("my-transport")]));
}
