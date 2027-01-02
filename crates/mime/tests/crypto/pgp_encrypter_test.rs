//! PgpEncrypterTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Crypto/PgpEncrypterTest.php

use php2rs_rustfony_mime::crypto::{PgpEncrypter, PgpOptions, PgpProcess, PgpSigner};
use php2rs_rustfony_mime::part::{Multipart, Part, Pgp};
use php2rs_rustfony_mime::{Error, Message};
use php2rs_rustfony_process::{Input, Process};

use super::pgp_testing_process::{
    KEY_EMAIL_ADDRESS, KEY_PASSWORD, TemporaryDir, decrypt, email, key, pulli, skipped_without_gpg,
};

fn is_runtime(error: &Error) -> bool {
    error.is_a("Symfony\\Component\\Mime\\Exception\\RuntimeException")
}

/// `(new PgpProcess())->encrypt('Hello there!', [$recipient => $key])`
/// fails with a message that has `expected`.
fn assert_encrypt_fails(process: &PgpProcess, recipient: &str, key: &str, expected: &str) {
    let error = process
        .encrypt(b"Hello there!", &[(recipient, key)], &[])
        .unwrap_err();
    assert!(is_runtime(&error), "{error}");
    assert!(error.message().contains(expected), "{error}");
}

/// `checkEncryptedMessage()`, and the encrypted part as a string.
fn encrypted_part(message: &Message) -> Vec<u8> {
    let Some(Part::Multipart(body)) = message.get_body() else {
        panic!("Message body is not encrypted.");
    };
    assert!(matches!(body.kind(), Multipart::PgpEncrypted));
    let parts = body.get_parts().unwrap();
    let [Part::Pgp(initialization), Part::Pgp(encrypted)] = &parts[..] else {
        panic!("Not two PGP parts.");
    };
    assert_eq!(Pgp::EncryptedInitialization, initialization.kind());
    assert_eq!(Pgp::EncryptedMessage, encrypted.kind());
    encrypted.to_string().unwrap()
}

/// The home directory is the test's own: when the default one does not
/// exist, each gpg creates it, and those of tests that run at the same time
/// stop with "can't create directory: File exists".
fn list_packets(armored: Vec<u8>) -> String {
    let home = TemporaryDir::new();
    let process = Process::new([
        "gpg",
        "--homedir",
        home.path().to_str().unwrap(),
        "--list-packets",
    ]);
    process.set_input(Some(Input::Text(armored))).unwrap();
    process.run().unwrap();
    process.get_output().unwrap() + &process.get_error_output().unwrap()
}

/// Whether gpg shows a recipient without its key id.
fn has_hidden_recipient(armored: Vec<u8>) -> bool {
    list_packets(armored).contains("keyid 0000000000000000")
}

fn decrypted(armored: &[u8]) -> String {
    decrypt(armored, &key("pgp_test_secret_key"), KEY_PASSWORD)
}

fn signer() -> PgpSigner {
    PgpSigner::new(
        &key("pgp_test_secret_key"),
        Some(&key("pgp_test_public_key")),
        Some(KEY_PASSWORD),
        PgpOptions::default(),
    )
}

#[test]
fn testPgpProcessCanEncryptCorrectly() {
    if skipped_without_gpg() {
        return;
    }
    let output = PgpProcess::default()
        .encrypt(
            b"Hello there!",
            &[(KEY_EMAIL_ADDRESS, &key("pgp_test_public_key"))],
            &[],
        )
        .unwrap();

    assert_eq!("Hello there!", decrypted(&output));
}

#[test]
fn testKeyPathIsNeverParsedAsAGpgOption() {
    if skipped_without_gpg() {
        return;
    }
    assert_encrypt_fails(
        &PgpProcess::default(),
        KEY_EMAIL_ADDRESS,
        "--version",
        "--import",
    );
}

#[test]
fn testKeyFileWithSeveralKeysIsRejected() {
    if skipped_without_gpg() {
        return;
    }
    let dir = TemporaryDir::new();
    let key_file = dir.path().join("keys.asc");
    let keys = ["pgp_test_public_key", "pgp_two_user_ids_public_key"]
        .map(|name| std::fs::read(key(name)).unwrap())
        .concat();
    std::fs::write(&key_file, keys).unwrap();

    assert_encrypt_fails(
        &PgpProcess::default(),
        KEY_EMAIL_ADDRESS,
        key_file.to_str().unwrap(),
        "must hold exactly one key, 2 found",
    );
}

#[test]
fn testKeyWithoutAUserIdForTheRecipientIsRejected() {
    if skipped_without_gpg() {
        return;
    }
    assert_encrypt_fails(
        &PgpProcess::default(),
        "someone@example.com",
        &key("pgp_test_public_key"),
        "has no user ID for \"someone@example.com\"",
    );
}

#[test]
fn testRevokedUserIdIsNotAUserIdForTheRecipient() {
    if skipped_without_gpg() {
        return;
    }
    assert_encrypt_fails(
        &PgpProcess::default(),
        "revoked@example.com",
        &key("pgp_user_id_comment_and_revoked_public_key"),
        "has no user ID for \"revoked@example.com\"",
    );
}

#[test]
fn testUserIdWithACommentAfterTheAddressMatchesTheRecipient() {
    if skipped_without_gpg() {
        return;
    }
    let output = PgpProcess::default()
        .encrypt(
            b"Hello there!",
            &[(
                "comment@example.com",
                &key("pgp_user_id_comment_and_revoked_public_key"),
            )],
            &[],
        )
        .unwrap();

    assert!(String::from_utf8_lossy(&output).contains("-----BEGIN PGP MESSAGE-----"));
}

#[test]
fn testEachRecipientIsEncryptedToTheKeyOfItsOwnFile() {
    if skipped_without_gpg() {
        return;
    }
    // This newer key also carries the "pgp@pulli.dev" user ID.
    let two_user_ids = key("pgp_two_user_ids_public_key");
    let test = key("pgp_test_public_key");
    let recipient_keys = [
        ("mallory@example.com", &*two_user_ids),
        (KEY_EMAIL_ADDRESS, &*test),
    ];
    let mut email = email("Secret content");
    email.to(["mallory@example.com"]).unwrap();
    email.bcc([pulli()]).unwrap();

    let encrypted = PgpEncrypter::default()
        .encrypt(&email, &recipient_keys)
        .unwrap();

    assert!(decrypted(&encrypted_part(&encrypted)).contains("Secret content"));
}

#[test]
fn testBccRecipientSharingAToRecipientKeyLeavesItsKeyIdVisible() {
    if skipped_without_gpg() {
        return;
    }
    let two_user_ids = key("pgp_two_user_ids_public_key");
    let recipient_keys = [
        ("mallory@example.com", &*two_user_ids),
        (KEY_EMAIL_ADDRESS, &*two_user_ids),
    ];
    let mut email = email("Secret content");
    email.to(["mallory@example.com"]).unwrap();
    email.bcc([pulli()]).unwrap();

    let encrypted = PgpEncrypter::default()
        .encrypt(&email, &recipient_keys)
        .unwrap();

    assert!(
        !has_hidden_recipient(encrypted_part(&encrypted)),
        "A Bcc recipient must not change how a To recipient key ID is shown."
    );
}

#[test]
#[cfg(unix)]
fn testTimeoutThrowsAMimeException() {
    use std::os::unix::fs::PermissionsExt;

    if skipped_without_gpg() {
        return;
    }
    let dir = TemporaryDir::new();
    let binary = dir.path().join("gpg");
    std::fs::write(&binary, "#!/bin/sh\nexec sleep 10\n").unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let process = PgpProcess::from_options(PgpOptions {
        binary: binary.to_str().unwrap().to_owned(),
        timeout: Some(0.1),
        ..PgpOptions::default()
    });

    assert_encrypt_fails(
        &process,
        KEY_EMAIL_ADDRESS,
        &key("pgp_test_public_key"),
        "exceeded the timeout",
    );
}

/// The tests' message to the key's address, encrypted for it.
fn encrypt_to_pulli(options: PgpOptions, text: &str) -> Message {
    let mut email = email(text);
    email.to([pulli()]).unwrap();
    PgpEncrypter::new(options)
        .encrypt(&email, &[(KEY_EMAIL_ADDRESS, &key("pgp_test_public_key"))])
        .unwrap()
}

#[test]
fn testEncrypting() {
    if skipped_without_gpg() {
        return;
    }
    let encrypted = encrypt_to_pulli(PgpOptions::default(), "Hello there!\n\nHow are you?");

    let string = String::from_utf8(encrypted.to_string().unwrap()).unwrap();
    assert!(string.contains("-----BEGIN PGP MESSAGE-----"));
    assert!(string.contains("-----END PGP MESSAGE-----"));
    assert!(decrypted(&encrypted_part(&encrypted)).contains("Hello there!"));
}

#[test]
fn testEncryptingAndSigning() {
    if skipped_without_gpg() {
        return;
    }
    let encrypted = encrypt_to_pulli(PgpOptions::default(), "Hello there!\n\nHow are you?");

    let string = String::from_utf8(encrypted.to_string().unwrap()).unwrap();
    assert!(string.contains("-----BEGIN PGP MESSAGE-----"));
    assert!(string.contains("-----END PGP MESSAGE-----"));
    assert!(!string.contains("-----BEGIN PGP SIGNATURE-----"));
    assert!(!string.contains("-----END PGP SIGNATURE-----"));
    assert!(decrypted(&encrypted_part(&encrypted)).contains("Hello there!"));
}

#[test]
fn testToRecipientKeyIdIsVisibleByDefault() {
    if skipped_without_gpg() {
        return;
    }
    let encrypted = encrypt_to_pulli(PgpOptions::default(), "Secret content");

    assert!(!has_hidden_recipient(encrypted_part(&encrypted)));
}

#[test]
fn testBccRecipientKeyIdIsHiddenByDefault() {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email("Secret content");
    email.to(["someone-else@example.com"]).unwrap();
    email.bcc([pulli()]).unwrap();

    let encrypted = PgpEncrypter::default()
        .encrypt(&email, &[(KEY_EMAIL_ADDRESS, &key("pgp_test_public_key"))])
        .unwrap();
    let message_part = encrypted_part(&encrypted);

    assert!(has_hidden_recipient(message_part.clone()));
    assert!(decrypted(&message_part).contains("Secret content"));
}

#[test]
fn testBccRecipientKeyIdIsHiddenWhenTheMessageWasSignedFirst() {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email("Secret content");
    email.to(["someone-else@example.com"]).unwrap();
    email.bcc([pulli()]).unwrap();
    let signed = signer().sign(&email).unwrap();

    let encrypted = PgpEncrypter::default()
        .encrypt(&signed, &[(KEY_EMAIL_ADDRESS, &key("pgp_test_public_key"))])
        .unwrap();

    assert!(has_hidden_recipient(encrypted_part(&encrypted)));
}

#[test]
fn testHideRecipientsOptionHidesToRecipients() {
    if skipped_without_gpg() {
        return;
    }
    let options = PgpOptions {
        hide_recipients: true,
        ..PgpOptions::default()
    };
    let encrypted = encrypt_to_pulli(options, "Secret content");

    assert!(has_hidden_recipient(encrypted_part(&encrypted)));
}

#[test]
fn testEncryptingAPreviouslySignedMessage() {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email("Hello there!\n\nHow are you?");
    email.to([pulli()]).unwrap();
    let signed = signer().sign(&email).unwrap();

    let encrypted = PgpEncrypter::default()
        .encrypt(&signed, &[(KEY_EMAIL_ADDRESS, &key("pgp_test_public_key"))])
        .unwrap();

    let decrypted = decrypted(&encrypted_part(&encrypted));
    for expected in [
        "multipart/signed",
        "application/pgp-signature",
        "-----BEGIN PGP SIGNATURE-----",
        "Hello there!",
    ] {
        assert!(decrypted.contains(expected), "{expected}");
    }
}
