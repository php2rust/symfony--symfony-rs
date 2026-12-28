//! Port of Symfony\Component\Uid\Tests\Command\InspectUuidCommandTest.php.
//!
//! Upstream: symfony/uid Tests/Command/InspectUuidCommandTest.php

use php2rs_rustfony_uid::command::inspect_uuid_command::InspectUuidCommand;
use symfony_console::tester::command_tester::CommandTester;

use super::Arg::S;
use super::{display, run};

fn tester() -> CommandTester {
    CommandTester::new(InspectUuidCommand::command().unwrap_or_else(|e| panic!("{e:?}")))
}

/// `execute(['uuid' => $uuid])` gives 0 and the table, for each pair.
fn assert_tables(pairs: &[(&str, &str)]) {
    let mut tester = tester();
    for (uuid, table) in pairs {
        assert_eq!(0, run(&mut tester, &[("uuid", S(uuid))]), "{uuid}");
        assert_eq!(*table, display(&mut tester), "{uuid}");
    }
}

#[test]
fn testInvalid() {
    let mut tester = tester();

    assert_eq!(1, run(&mut tester, &[("uuid", S("foobar"))]));
    assert!(display(&mut tester).contains("Invalid UUID."));
}

#[test]
fn testNil() {
    assert_tables(&[(
        "00000000-0000-0000-0000-000000000000",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 nil                                   \n",
            "  toRfc4122 (canonical)   00000000-0000-0000-0000-000000000000  \n",
            "  toBase58                1111111111111111111111                \n",
            "  toBase32                00000000000000000000000000            \n",
            "  toHex                   0x00000000000000000000000000000000    \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testUnknown() {
    assert_tables(&[
        (
            "461cc9b9-2397-0dba-91e9-33af4c63f7ec",
            concat!(
                " ----------------------- -------------------------------------- \n",
                "  Label                   Value                                 \n",
                " ----------------------- -------------------------------------- \n",
                "  Version                 0                                     \n",
                "  toRfc4122 (canonical)   461cc9b9-2397-0dba-91e9-33af4c63f7ec  \n",
                "  toBase58                9f9nftX6dw4oVPm5uT17um                \n",
                "  toBase32                263K4VJ8WQ1PX93T9KNX667XZC            \n",
                "  toHex                   0x461cc9b923970dba91e933af4c63f7ec    \n",
                " ----------------------- -------------------------------------- \n",
                "\n",
                "",
            ),
        ),
        (
            "461cc9b9-2397-2dba-91e9-33af4c63f7ec",
            concat!(
                " ----------------------- -------------------------------------- \n",
                "  Label                   Value                                 \n",
                " ----------------------- -------------------------------------- \n",
                "  Version                 2                                     \n",
                "  toRfc4122 (canonical)   461cc9b9-2397-2dba-91e9-33af4c63f7ec  \n",
                "  toBase58                9f9nftX6fjLfNnvSAHMV7Z                \n",
                "  toBase32                263K4VJ8WQ5PX93T9KNX667XZC            \n",
                "  toHex                   0x461cc9b923972dba91e933af4c63f7ec    \n",
                " ----------------------- -------------------------------------- \n",
                "\n",
                "",
            ),
        ),
        (
            "461cc9b9-2397-adba-91e9-33af4c63f7ec",
            concat!(
                " ----------------------- -------------------------------------- \n",
                "  Label                   Value                                 \n",
                " ----------------------- -------------------------------------- \n",
                "  Version                 10                                    \n",
                "  toRfc4122 (canonical)   461cc9b9-2397-adba-91e9-33af4c63f7ec  \n",
                "  toBase58                9f9nftX6nvS6vPZqBckwvj                \n",
                "  toBase32                263K4VJ8WQNPX93T9KNX667XZC            \n",
                "  toHex                   0x461cc9b92397adba91e933af4c63f7ec    \n",
                " ----------------------- -------------------------------------- \n",
                "\n",
                "",
            ),
        ),
        (
            "461cc9b9-2397-cdba-91e9-33af4c63f7ec",
            concat!(
                " ----------------------- -------------------------------------- \n",
                "  Label                   Value                                 \n",
                " ----------------------- -------------------------------------- \n",
                "  Version                 12                                    \n",
                "  toRfc4122 (canonical)   461cc9b9-2397-cdba-91e9-33af4c63f7ec  \n",
                "  toBase58                9f9nftX6pihxonjBST7K8X                \n",
                "  toBase32                263K4VJ8WQSPX93T9KNX667XZC            \n",
                "  toHex                   0x461cc9b92397cdba91e933af4c63f7ec    \n",
                " ----------------------- -------------------------------------- \n",
                "\n",
                "",
            ),
        ),
    ]);
}

#[test]
fn testV1() {
    assert_tables(&[(
        "4c8e3a2a-5993-11eb-a861-2bf05af69e52",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 1                                     \n",
            "  toRfc4122 (canonical)   4c8e3a2a-5993-11eb-a861-2bf05af69e52  \n",
            "  toBase58                ATJGVdrgFqvc6thDFXv1Qu                \n",
            "  toBase32                2CHRX2MPCK27NTGR9BY1DFD7JJ            \n",
            "  toHex                   0x4c8e3a2a599311eba8612bf05af69e52    \n",
            " ----------------------- -------------------------------------- \n",
            "  Time                    2021-01-18 13:44:34.438609 UTC        \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV3() {
    assert_tables(&[(
        "d108a1a0-957e-3c77-b110-d3f912374439",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 3                                     \n",
            "  toRfc4122 (canonical)   d108a1a0-957e-3c77-b110-d3f912374439  \n",
            "  toBase58                Sp7q16VVeC7zPsMPVEToq2                \n",
            "  toBase32                6H12GT15BY7HVV246KZ493EH1S            \n",
            "  toHex                   0xd108a1a0957e3c77b110d3f912374439    \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV4() {
    assert_tables(&[(
        "705c6eab-a535-4f49-bd51-436d0e81206a",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 4                                     \n",
            "  toRfc4122 (canonical)   705c6eab-a535-4f49-bd51-436d0e81206a  \n",
            "  toBase58                EsjuVs1nd42xt7jSB8hNQH                \n",
            "  toBase32                3GBHQAQ99N9X4VTMA3DM78283A            \n",
            "  toHex                   0x705c6eaba5354f49bd51436d0e81206a    \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV5() {
    assert_tables(&[(
        "4ec6c3ad-de94-5f75-b5f0-ad56661a30c4",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 5                                     \n",
            "  toRfc4122 (canonical)   4ec6c3ad-de94-5f75-b5f0-ad56661a30c4  \n",
            "  toBase58                AjCoyQeK6TtFemqYWV5uKZ                \n",
            "  toBase32                2ERV1TVQMMBXTVBW5DASK1MC64            \n",
            "  toHex                   0x4ec6c3adde945f75b5f0ad56661a30c4    \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV6() {
    assert_tables(&[(
        "1eb59937-b0a7-6288-a861-db3dc2d8d4db",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 6                                     \n",
            "  toRfc4122 (canonical)   1eb59937-b0a7-6288-a861-db3dc2d8d4db  \n",
            "  toBase58                4nwhs6vwvNU2AbcCSD1XP8                \n",
            "  toBase32                0YPPCKFC57CA4AGREV7Q1DHN6V            \n",
            "  toHex                   0x1eb59937b0a76288a861db3dc2d8d4db    \n",
            " ----------------------- -------------------------------------- \n",
            "  Time                    2021-01-18 13:45:52.427892 UTC        \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV7() {
    assert_tables(&[(
        "017f22e2-79b0-7cc3-98c4-dc0c0c07398f",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 7                                     \n",
            "  toRfc4122 (canonical)   017f22e2-79b0-7cc3-98c4-dc0c0c07398f  \n",
            "  toBase58                1BihbxwwQ4NZZpKRH9JDCz                \n",
            "  toBase32                01FWHE4YDGFK1SHH6W1G60EECF            \n",
            "  toHex                   0x017f22e279b07cc398c4dc0c0c07398f    \n",
            " ----------------------- -------------------------------------- \n",
            "  Time                    2022-02-22 19:22:22.000816 UTC        \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}

#[test]
fn testV8() {
    assert_tables(&[(
        "017f22e2-79b0-8cc3-98c4-dc0c0c07398f",
        concat!(
            " ----------------------- -------------------------------------- \n",
            "  Label                   Value                                 \n",
            " ----------------------- -------------------------------------- \n",
            "  Version                 8                                     \n",
            "  toRfc4122 (canonical)   017f22e2-79b0-8cc3-98c4-dc0c0c07398f  \n",
            "  toBase58                1BihbxwwQxWVWWu6QZUPot                \n",
            "  toBase32                01FWHE4YDGHK1SHH6W1G60EECF            \n",
            "  toHex                   0x017f22e279b08cc398c4dc0c0c07398f    \n",
            " ----------------------- -------------------------------------- \n",
            "\n",
            "",
        ),
    )]);
}
