//! Port of Symfony\Component\HttpKernel\Tests\Profiler\FileProfilerStorageTest.php.
//!
//! Each test has its own folder (PHP's tests share one, run one at a
//! time).
//!
//! Upstream: symfony/http-kernel Tests/Profiler/FileProfilerStorageTest.php

use std::fmt::Write as _;
use std::fs;
use std::io::{Cursor, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock, php_array};
use php2rs_rustfony_http_kernel::exception::instance_of;
use php2rs_rustfony_http_kernel::profiler::{
    FileProfilerStorage, Find, Profile, ProfileRef, ProfilerStorageInterface,
};
use rstest::{fixture, rstest};

/// `setUp()`/`tearDown()`: a storage in an empty folder of its own.
pub struct Storage {
    base: PathBuf,
    pub tmp_dir: PathBuf,
    pub store: FileProfilerStorage,
}

impl Drop for Storage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[fixture]
pub fn storage() -> Storage {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir().join(format!(
        "sf_profiler_rs_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&base);
    let tmp_dir = base.join("sf_profiler_file_storage");
    let storage = FileProfilerStorage::new(&format!("file:{}", tmp_dir.to_string_lossy())).unwrap();
    storage.purge();
    Storage {
        base,
        tmp_dir,
        store: storage,
    }
}

#[expect(clippy::unnecessary_wraps, reason = "setUrl() takes ?string")]
fn url(url: &str) -> Option<PhpString> {
    Some(PhpString::from(url))
}

#[expect(clippy::unnecessary_wraps, reason = "setIp() takes ?string")]
fn ip(ip: &str) -> Option<PhpString> {
    Some(PhpString::from(ip))
}

fn find(s: &Storage, ip: &str, url: &str, limit: i64, method: &str) -> Vec<PhpArray> {
    s.store
        .find(&Find::new(Some(ip), Some(url), Some(limit), Some(method)))
        .unwrap()
}

fn read(s: &Storage, token: &str) -> Option<ProfileRef> {
    s.store.read(token).unwrap()
}

fn tokens(rows: &[PhpArray]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            row.get(&Key::from("token"))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |t| {
                    String::from_utf8_lossy(t.as_bytes()).into_owned()
                })
        })
        .collect()
}

fn timestamp(relative: &str) -> i64 {
    DateTimeImmutable::new(relative, None)
        .unwrap()
        .get_timestamp()
}

#[rstest]
fn testStore(storage: Storage) {
    for i in 0..10 {
        let profile = Profile::new(format!("token_{i}"));
        profile.set_ip(ip("127.0.0.1"));
        profile.set_url(url("http://foo.bar"));
        profile.set_method("GET");
        storage.store.write(&profile).unwrap();
    }
    assert_eq!(
        10,
        find(&storage, "127.0.0.1", "http://foo.bar", 20, "GET").len(),
        "->write() stores data in the storage"
    );
}

#[rstest]
fn testChildren(storage: Storage) {
    let parent_profile = Profile::new("token_parent");
    parent_profile.set_ip(ip("127.0.0.1"));
    parent_profile.set_url(url("http://foo.bar/parent"));
    parent_profile.set_status_code(200);
    parent_profile.set_method("GET");

    let child_profile = Profile::new("token_child");
    child_profile.set_ip(ip("127.0.0.1"));
    child_profile.set_url(url("http://foo.bar/child"));
    child_profile.set_status_code(200);
    child_profile.set_method("GET");

    parent_profile.add_child(&child_profile);

    storage.store.write(&parent_profile).unwrap();
    storage.store.write(&child_profile).unwrap();

    // Load them from storage
    let parent_profile = read(&storage, "token_parent").unwrap();
    let child_profile = read(&storage, "token_child").unwrap();

    // Check child has link to parent
    assert!(child_profile.get_parent().is_some());
    assert_eq!(
        Some(parent_profile.get_token()),
        child_profile.get_parent_token()
    );

    // Check parent has child
    let children = parent_profile.get_children();
    assert_eq!(1, children.len());
    assert_eq!(child_profile.get_token(), children[0].get_token());
}

#[rstest]
fn testStoreSpecialCharsInUrl(storage: Storage) {
    // The storage accepts special characters in URLs (Even though URLs are not
    // supposed to contain them)
    for (token, address, message) in [
        (
            "simple_quote",
            "http://foo.bar/'",
            "->write() accepts single quotes in URL",
        ),
        (
            "double_quote",
            "http://foo.bar/\"",
            "->write() accepts double quotes in URL",
        ),
        (
            "backslash",
            "http://foo.bar/\\",
            "->write() accepts backslash in URL",
        ),
        (
            "comma",
            "http://foo.bar/,",
            "->write() accepts comma in URL",
        ),
    ] {
        let profile = Profile::new(token);
        profile.set_url(url(address));
        profile.set_ip(ip("127.0.0.1"));
        profile.set_status_code(200);
        profile.set_method("GET");

        storage.store.write(&profile).unwrap();
        assert!(read(&storage, token).is_some(), "{message}");
    }
}

#[rstest]
fn testStoreDuplicateToken(storage: Storage) {
    let profile = Profile::new("token");
    profile.set_url(url("http://example.com/"));
    profile.set_ip(ip("127.0.0.1"));
    profile.set_status_code(200);
    profile.set_method("GET");

    assert!(
        storage.store.write(&profile).unwrap(),
        "->write() returns true when the token is unique"
    );

    profile.set_url(url("http://example.net/"));

    assert!(
        storage.store.write(&profile).unwrap(),
        "->write() returns true when the token is already present in the storage"
    );
    assert_eq!(
        url("http://example.net/"),
        read(&storage, "token").unwrap().get_url(),
        "->write() overwrites the current profile data"
    );

    assert_eq!(
        1,
        find(&storage, "", "", 1000, "").len(),
        "->find() does not return the same profile twice"
    );
}

#[rstest]
fn testStoreTokenWithDash(storage: Storage) {
    let profile = Profile::new("a-token");
    profile.set_url(url("http://example.com/"));
    profile.set_ip(ip("127.0.0.1"));
    profile.set_status_code(200);
    profile.set_method("GET");

    assert!(storage.store.write(&profile).unwrap());
    assert_eq!(
        url("http://example.com/"),
        read(&storage, "a-token").unwrap().get_url()
    );
}

#[rstest]
fn testWriteCompressesTheProfile(storage: Storage) {
    use std::io::Read as _;

    let long = format!("http://example.com/{}", "a".repeat(1000));
    let profile = Profile::new("token");
    profile.set_url(url(&long));
    profile.set_ip(ip("127.0.0.1"));
    profile.set_status_code(200);
    profile.set_method("GET");

    assert!(storage.store.write(&profile).unwrap());

    let data = fs::read(storage.tmp_dir.join("en/ok/token")).unwrap();
    assert!(data.len() < 500);
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(&data[..])
        .read_to_end(&mut plain)
        .unwrap();
    assert!(
        plain
            .windows(long.len())
            .any(|window| window == long.as_bytes())
    );
    assert_eq!(url(&long), read(&storage, "token").unwrap().get_url());
}

#[rstest]
fn testReadDoesNotLeaveTheStorageFolder(storage: Storage) {
    let outside = storage
        .tmp_dir
        .parent()
        .unwrap()
        .join("sf_profiler_outside");
    let data = php_array! {
        "token" => "outside",
        "parent" => Value::Null,
        "children" => PhpArray::new(),
        "data" => PhpArray::new(),
        "ip" => "127.0.0.1",
        "method" => "GET",
        "url" => "http://example.com/",
        "time" => clock::time(),
        "status_code" => 200,
        "virtual_type" => "request",
    };
    fs::write(&outside, serialize(&Value::Array(data)).as_bytes()).unwrap();

    // the sharding folders must exist for the ".." segments to resolve
    fs::create_dir_all(storage.tmp_dir.join("de/si")).unwrap();

    assert!(read(&storage, "../../../sf_profiler_outside").is_none());
    fs::remove_file(outside).unwrap();
}

#[rstest]
#[case::slash("../../../evil")]
#[case::backslash("..\\..\\..\\evil")]
#[case::dot("evil.token")]
#[case::null_byte("evil\0token")]
#[case::trailing_new_line("eviltoken\n")]
fn testReadInvalidToken(storage: Storage, #[case] token: &str) {
    assert!(read(&storage, token).is_none());
}

#[rstest]
#[case::slash("../../../evil")]
#[case::backslash("..\\..\\..\\evil")]
#[case::dot("evil.token")]
#[case::null_byte("evil\0token")]
#[case::trailing_new_line("eviltoken\n")]
fn testWriteInvalidToken(storage: Storage, #[case] token: &str) {
    let profile = Profile::new(token);
    profile.set_ip(ip("127.0.0.1"));
    profile.set_method("GET");

    let error = storage.store.write(&profile).unwrap_err();
    assert!(instance_of(&*error, "InvalidArgumentException"));
}

#[rstest]
fn testRetrieveByIp(storage: Storage) {
    let profile = Profile::new("token");
    profile.set_ip(ip("127.0.0.1"));
    profile.set_method("GET");
    storage.store.write(&profile).unwrap();

    assert_eq!(
        1,
        find(&storage, "127.0.0.1", "", 10, "GET").len(),
        "->find() retrieve a record by IP"
    );
    assert_eq!(
        0,
        find(&storage, "127.0.%.1", "", 10, "GET").len(),
        "->find() does not interpret a \"%\" as a wildcard in the IP"
    );
    assert_eq!(
        0,
        find(&storage, "127.0._.1", "", 10, "GET").len(),
        "->find() does not interpret a \"_\" as a wildcard in the IP"
    );
}

fn find_status(storage: &Storage, status_code: &str) -> Vec<PhpArray> {
    storage
        .store
        .find(&Find::new(None, None, Some(10), None).status_code(Some(status_code)))
        .unwrap()
}

#[rstest]
fn testRetrieveByStatusCode(storage: Storage) {
    let profile200 = Profile::new("statuscode200");
    profile200.set_status_code(200);
    storage.store.write(&profile200).unwrap();

    let profile404 = Profile::new("statuscode404");
    profile404.set_status_code(404);
    storage.store.write(&profile404).unwrap();

    assert_eq!(
        1,
        find_status(&storage, "200").len(),
        "->find() retrieve a record by Status code 200"
    );
    assert_eq!(
        1,
        find_status(&storage, "404").len(),
        "->find() retrieve a record by Status code 404"
    );
}

#[rstest]
fn testRetrieveByStatusCodeZero(storage: Storage) {
    let succeeded = Profile::new("exitcode0");
    succeeded.set_status_code(0);
    storage.store.write(&succeeded).unwrap();

    let failed = Profile::new("exitcode1");
    failed.set_status_code(1);
    storage.store.write(&failed).unwrap();

    assert_eq!(
        vec!["exitcode0".to_owned()],
        tokens(&find_status(&storage, "0")),
        "->find() retrieve a record by exit code 0"
    );
}

#[rstest]
fn testRetrieveByUrl(storage: Storage) {
    for (token, address) in [
        ("simple_quote", "http://foo.bar/'"),
        ("double_quote", "http://foo.bar/\""),
        ("backslash", "http://foo\\bar/"),
        ("percent", "http://foo.bar/%"),
        ("underscore", "http://foo.bar/_"),
        ("semicolon", "http://foo.bar/;"),
        ("webp", "http://foo.bar/img.webp"),
    ] {
        let profile = Profile::new(token);
        profile.set_ip(ip("127.0.0.1"));
        profile.set_url(url(address));
        profile.set_method("GET");
        storage.store.write(&profile).unwrap();
    }

    for (address, count, message) in [
        (
            "http://foo.bar/'",
            1,
            "->find() accepts single quotes in URLs",
        ),
        (
            "http://foo.bar/\"",
            1,
            "->find() accepts double quotes in URLs",
        ),
        ("http://foo\\bar/", 1, "->find() accepts backslash in URLs"),
        ("http://foo.bar/;", 1, "->find() accepts semicolon in URLs"),
        (
            "http://foo.bar/%",
            1,
            "->find() does not interpret a \"%\" as a wildcard in the URL",
        ),
        (
            "http://foo.bar/_",
            1,
            "->find() does not interpret a \"_\" as a wildcard in the URL",
        ),
        (
            "!.webp",
            6,
            "->find() does not interpret a \"!\" at the beginning as a negation operator in the URL",
        ),
    ] {
        assert_eq!(
            count,
            find(&storage, "127.0.0.1", address, 10, "GET").len(),
            "{message}"
        );
    }
}

#[rstest]
fn testStoreTime(storage: Storage) {
    let start = clock::time();
    let mut now = start;

    for i in 0..3 {
        now += 60;
        let profile = Profile::new(format!("time_{i}"));
        profile.set_ip(ip("127.0.0.1"));
        profile.set_url(url("http://foo.bar"));
        profile.set_time(now);
        profile.set_method("GET");
        storage.store.write(&profile).unwrap();
    }

    let records = storage
        .store
        .find(
            &Find::new(Some(""), Some(""), Some(3), Some("GET"))
                .between(Some(start), Some(start + 3 * 60)),
        )
        .unwrap();
    assert_eq!(
        3,
        records.len(),
        "->find() returns all previously added records"
    );
    assert_eq!(
        vec!["time_2", "time_1", "time_0"],
        tokens(&records),
        "->find() returns records ordered by time in descendant order"
    );

    let records = storage
        .store
        .find(
            &Find::new(Some(""), Some(""), Some(3), Some("GET"))
                .between(Some(start), Some(start + 2 * 60)),
        )
        .unwrap();
    assert_eq!(
        2,
        records.len(),
        "->find() should return only first two of the previously added records"
    );
}

#[rstest]
fn testRetrieveByEmptyUrlAndIp(storage: Storage) {
    for i in 0..5 {
        let profile = Profile::new(format!("token_{i}"));
        profile.set_method("GET");
        storage.store.write(&profile).unwrap();
    }
    assert_eq!(
        5,
        find(&storage, "", "", 10, "GET").len(),
        "->find() returns all previously added records"
    );
    storage.store.purge();
}

#[rstest]
fn testRetrieveByMethodAndLimit(storage: Storage) {
    for method in ["POST", "GET"] {
        for i in 0..5 {
            let profile = Profile::new(format!("token_{i}{method}"));
            profile.set_method(method);
            storage.store.write(&profile).unwrap();
        }
    }

    assert_eq!(5, find(&storage, "", "", 5, "POST").len());

    storage.store.purge();
}

#[rstest]
fn testPurge(storage: Storage) {
    let profile = Profile::new("token1");
    profile.set_ip(ip("127.0.0.1"));
    profile.set_url(url("http://example.com/"));
    profile.set_method("GET");
    profile.set_status_code(200);
    storage.store.write(&profile).unwrap();

    assert!(read(&storage, "token1").is_some());
    assert_eq!(1, find(&storage, "127.0.0.1", "", 10, "GET").len());

    let profile = Profile::new("token2");
    profile.set_ip(ip("127.0.0.1"));
    profile.set_url(url("http://example.net/"));
    profile.set_method("GET");
    profile.set_status_code(200);
    storage.store.write(&profile).unwrap();

    assert!(read(&storage, "token2").is_some());
    assert_eq!(2, find(&storage, "127.0.0.1", "", 10, "GET").len());

    storage.store.purge();

    assert!(
        read(&storage, "token").is_none(),
        "->purge() removes all data stored by profiler"
    );
    assert_eq!(
        0,
        find(&storage, "127.0.0.1", "", 10, "GET").len(),
        "->purge() removes all items from index"
    );
}

#[rstest]
fn testDuplicates(storage: Storage) {
    for i in 1..=5 {
        let profile = Profile::new(format!("foo{i}"));
        profile.set_ip(ip("127.0.0.1"));
        profile.set_url(url("http://example.net/"));
        profile.set_method("GET");

        // three duplicates
        storage.store.write(&profile).unwrap();
        storage.store.write(&profile).unwrap();
        storage.store.write(&profile).unwrap();
    }
    assert_eq!(
        3,
        find(&storage, "127.0.0.1", "http://example.net/", 3, "GET").len(),
        "->find() method returns incorrect number of entries"
    );
}

#[rstest]
fn testStatusCode(storage: Storage) {
    let profile = Profile::new("token1");
    profile.set_status_code(200);
    storage.store.write(&profile).unwrap();

    let profile = Profile::new("token2");
    profile.set_status_code(404);
    storage.store.write(&profile).unwrap();

    let tokens = find(&storage, "", "", 10, "");
    assert_eq!(2, tokens.len());
    for row in &tokens {
        let code = row.get(&Key::from("status_code")).unwrap();
        let code = php2rs_compatibility_tools::value::numeric::int_cast(code);
        assert!([200, 404].contains(&code));
    }
}

#[rstest]
fn testHasErrors(storage: Storage) {
    let profile = Profile::new("token_with_errors");
    profile.set_ip(ip("127.0.0.1"));
    profile.set_url(url("http://foo.bar/error"));
    profile.set_method("GET");
    profile.set_status_code(500);
    profile.set_has_errors(true);
    storage.store.write(&profile).unwrap();

    let profile = Profile::new("token_without_errors");
    profile.set_ip(ip("127.0.0.1"));
    profile.set_url(url("http://foo.bar/success"));
    profile.set_method("GET");
    profile.set_status_code(200);
    profile.set_has_errors(false);
    storage.store.write(&profile).unwrap();

    let loaded_profile = read(&storage, "token_with_errors").unwrap();
    assert!(
        loaded_profile.has_errors(),
        "->read() restores hasErrors=true on the Profile object"
    );

    let loaded_profile = read(&storage, "token_without_errors").unwrap();
    assert!(
        !loaded_profile.has_errors(),
        "->read() restores hasErrors=false on the Profile object"
    );
}

#[rstest]
fn testHasErrorsBackwardCompatibility(storage: Storage) {
    // Test backward compatibility with old CSV lines that don't have has_errors field
    let file = storage.tmp_dir.join("index.csv");
    let time = clock::time();

    // Write an old-format CSV line (8 fields, no has_errors)
    fs::write(
        file,
        format!("old_token,127.0.0.1,GET,http://foo.bar/old,{time},,200,request\n"),
    )
    .unwrap();

    let tokens = find(&storage, "", "", 10, "");
    assert_eq!(1, tokens.len());
    assert_eq!(
        Some(&Value::Bool(false)),
        tokens[0].get(&Key::from("has_errors")),
        "->find() returns has_errors=false for old CSV lines without the field"
    );
}

#[rstest]
fn testHasDump(storage: Storage) {
    for (token, has_dump) in [("token_with_dump", true), ("token_without_dump", false)] {
        let profile = Profile::new(token);
        profile.set_ip(ip("127.0.0.1"));
        profile.set_url(url("http://example.net/"));
        profile.set_method("GET");
        profile.set_status_code(200);
        profile.set_has_dump(has_dump);
        storage.store.write(&profile).unwrap();
    }

    assert!(read(&storage, "token_with_dump").unwrap().has_dump());
    assert!(!read(&storage, "token_without_dump").unwrap().has_dump());
}

#[rstest]
fn testHasDumpBackwardCompatibility(storage: Storage) {
    // Test backward compatibility with old CSV lines that don't have has_errors field
    let file = storage.tmp_dir.join("index.csv");
    let time = clock::time();

    // Write an old-format CSV line (9 fields, no has_errors)
    fs::write(
        file,
        format!("old_token,127.0.0.1,GET,http://foo.bar/old,{time},,200,request,,\n"),
    )
    .unwrap();

    let tokens = find(&storage, "", "", 10, "");
    assert_eq!(1, tokens.len());
    assert_eq!(
        Some(&Value::Bool(false)),
        tokens[0].get(&Key::from("has_dump")),
        "->find() returns has_dump=false for old CSV lines without the field"
    );
}

#[rstest]
fn testMultiRowIndexFile(storage: Storage) {
    let iteration = 3;
    for i in 0..iteration {
        let profile = Profile::new(format!("token{i}"));
        profile.set_ip(ip(&format!("127.0.0.{i}")));
        profile.set_url(url(&format!("http://foo.bar/{i}")));

        storage.store.write(&profile).unwrap();
        storage.store.write(&profile).unwrap();
        storage.store.write(&profile).unwrap();
    }

    let index = fs::read(storage.tmp_dir.join("index.csv")).unwrap();
    let mut rows = index.split_inclusive(|&b| b == b'\n');
    for i in 0..iteration {
        let row = php2rs_rustfony_http_kernel::profiler::str_getcsv(rows.next().unwrap());
        let field = |n: usize| String::from_utf8(row[n].clone().unwrap()).unwrap();
        assert_eq!(format!("token{i}"), field(0));
        assert_eq!(format!("127.0.0.{i}"), field(1));
        assert_eq!(format!("http://foo.bar/{i}"), field(3));
    }
    assert!(rows.next().is_none());
}

/// `provideExpiredProfiles()`: the index rows by their age.
fn expired_profiles(rows: &[(&str, &str)]) -> String {
    rows.iter()
        .enumerate()
        .fold(String::new(), |mut index, (i, (age, virtual_type))| {
            let time = if "abc" == *age {
                "abc".to_owned()
            } else {
                timestamp(age).to_string()
            };
            let _ = writeln!(
                index,
                "token{i},127.0.0.{i},,http://foo.bar/{i},{time},,{virtual_type}"
            );
            index
        })
}

#[rstest]
#[case::one_unexpired_profile(&[("-1 hour", "")], "0")]
#[case::one_unexpired_profile_with_virtual_type(&[("-1 hour", "virtual")], "0")]
#[case::one_expired_profile(&[("-3 days", "")], "48")]
#[case::one_expired_profile_with_virtual_type(&[("-3 days", "virtual")], "55")]
#[case::multiple_expired_profiles(&[("-4 days", ""), ("-3 days", ""), ("-1 hour", "")], "96")]
#[case::expired_profiles_around_a_non_numeric_time(
    &[("-4 days", ""), ("abc", ""), ("-3 days", ""), ("-1 hour", "")],
    "137"
)]
#[case::multiple_expired_profiles_with_virtual_type(
    &[("-4 days", "virtual"), ("-3 days", "virtual"), ("-1 hour", "virtual")],
    "110"
)]
fn testRemoveExpiredProfiles(
    storage: Storage,
    #[case] index: &[(&str, &str)],
    #[case] expected_offset: &str,
) {
    let file = storage.tmp_dir.join("index.csv");
    fs::write(file, expired_profiles(index)).unwrap();

    storage.store.remove_expired_profiles().unwrap();

    assert_eq!(
        expected_offset,
        fs::read_to_string(storage.tmp_dir.join("index.csv.offset")).unwrap()
    );
}

fn write_aged(storage: &Storage, rows: &[(&str, &str)]) {
    for (token, time) in rows {
        let profile = Profile::new(*token);
        profile.set_time(timestamp(time));
        storage.store.write(&profile).unwrap();
    }
}

fn find_all(storage: &Storage) -> Vec<String> {
    tokens(
        &storage
            .store
            .find(&Find::new(None, None, Some(10), None))
            .unwrap(),
    )
}

#[rstest]
fn testFindSkipsExpiredProfiles(storage: Storage) {
    write_aged(
        &storage,
        &[
            ("token0", "-4 days"),
            ("token1", "-3 days"),
            ("token2", "-1 hour"),
        ],
    );

    storage.store.remove_expired_profiles().unwrap();

    assert_eq!(vec!["token2".to_owned()], find_all(&storage));
}

#[rstest]
fn testFindIgnoresOffsetPastTheEndOfTheIndex(storage: Storage) {
    write_aged(&storage, &[("token0", "-4 days"), ("token1", "-3 days")]);

    storage.store.remove_expired_profiles().unwrap();

    fs::remove_file(storage.tmp_dir.join("index.csv")).unwrap();
    storage.store.write(&Profile::new("token2")).unwrap();

    assert_eq!(vec!["token2".to_owned()], find_all(&storage));
}

#[rstest]
fn testReadLineFromFile() {
    let mut h = Cursor::new(b"line1\n\n\nline2\n".to_vec());
    h.seek(SeekFrom::End(0)).unwrap();

    assert_eq!(
        Some(b"line2".to_vec()),
        FileProfilerStorage::read_line_from_file(&mut h).unwrap()
    );
    assert_eq!(
        Some(b"line1".to_vec()),
        FileProfilerStorage::read_line_from_file(&mut h).unwrap()
    );
}

#[rstest]
fn testRemoveExpiredProfilesIgnoresOffsetPastTheEndOfTheIndex(storage: Storage) {
    let three_days_ago = timestamp("-3 days");
    let file = storage.tmp_dir.join("index.csv");
    fs::write(
        &file,
        format!("token0,127.0.0.0,,http://foo.bar/0,{three_days_ago},,\n"),
    )
    .unwrap();
    fs::write(storage.tmp_dir.join("index.csv.offset"), "1000").unwrap();

    storage.store.remove_expired_profiles().unwrap();

    assert_eq!(
        "48",
        fs::read_to_string(storage.tmp_dir.join("index.csv.offset")).unwrap()
    );
}
