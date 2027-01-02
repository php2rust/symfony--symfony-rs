<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Ldap

Private workspace crate: a port of `symfony/ldap` v8.2.3 (`5647564e`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_ldap::{Ldap, LdapInterface as _};
use php2rs_rustfony_ldap::ldap_interface::ESCAPE_FILTER;

let ldap = Ldap::create("ext_ldap", PhpArray::new()).unwrap();
assert_eq!("\\2a", ldap.escape("*", "", ESCAPE_FILTER));
```

The `ext_ldap` adapter does what PHP's ext-ldap does, on the crate's own
LDAPv3 client (`php_ldap`, PLAN.md "LDAP client" row): BER, RFC 4515
filters, simple and SASL (`EXTERNAL`, `PLAIN`) binds, StartTLS and
`ldaps://` on rustls, `ldapi://` on Unix sockets, WhoAmI, search with the
paged results control, add, modify, delete and rename. Result codes and
their texts are OpenLDAP's, as `ldap_errno()` and `ldap_error()` give
them. Entry values are byte strings (`PhpString`), so binary attributes
keep their bytes, and attributes keep the order the server gives.

| Contract | Source | Evidence |
|---|---|---|
| `Ldap` (`create()` with the `ext_ldap` adapter, `bind()`, `saslBind()`, `whoami()`, `query()`, `getEntryManager()`, `escape()`) and the `LdapInterface` | `Ldap.php`, `LdapInterface.php` | LdapTest |
| `Entry` (DN, attributes with a case-insensitive lookup, set and remove) | `Entry.php` | EntryTest |
| The exceptions as one error with a class (`ConnectionException`, `AlreadyExistsException`, `ConnectionTimeoutException`, `InvalidCredentialsException`, `InvalidSearchCredentialsException`, `DriverNotFoundException`, `NotBoundException`, `UpdateOperationException`, `LdapException`, the option resolver's exceptions) | `Exception/*.php` | the tests below |
| The adapter interfaces, `AbstractConnection` and `AbstractQuery` (their options) | `Adapter/*.php` | AdapterTest |
| ext-ldap `Adapter`, `Connection` (options, encryption, binds and their errors, `whoami()`), `ConnectionOptions`, `Query` (scopes, deref, size limit, timeout, paging), `Collection`, `EntryManager` (add, update, remove, rename, move, attribute values, `applyOperations()`), `UpdateOperation`; `ldap_escape()` with the DN fix of the adapter | `Adapter/ExtLdap/*.php` | AdapterTest, LdapManagerTest, EntryManagerTest |
| `LdapUser`, `LdapUserProvider` (search, password attribute, extra fields, the role fetchers, `upgradePassword()`), `LdapAuthenticator`, `LdapBadge`, `CheckLdapCredentialsListener` (feature `security`); `RoleFetcherInterface`, `AssignDefaultRoles`, `MemberOfRoles` | `Security/*.php` | LdapUserTest, LdapUserProviderTest, LdapAuthenticatorTest, CheckLdapCredentialsListenerTest |

The integration tests (AdapterTest, LdapManagerTest) need an LDAP
server, as upstream's do: `LDAP_HOST` and `LDAP_PORT` name it, and
without them the tests skip. Symfony's CI server is
`bitnamilegacy/openldap` with `LDAP_ROOT=dc=symfony,dc=com`, admin
`cn=admin,dc=symfony,dc=com` / `symfony`, and upstream's
`Tests/Fixtures/data/fixtures.ldif` loaded (then
`cn=a,ou=users,dc=symfony,dc=com` deleted). `testSaslBind` skips, as
upstream's does, when the server has no StartTLS.

Differences from PHP:

- SASL binds support `EXTERNAL` and `PLAIN`; another mechanism gives
  result code -6 (`Unknown authentication method`), as libldap does
  without Cyrus SASL.
- TLS trusts no server that ext-ldap (Debian's, with GnuTLS) refuses
  (recorded from PHP 8.4.27, `scripts/record.sh tls-trust`). It also
  refuses a certificate that has the host only as its common name, and one
  that is for clients only. Without `X_TLS_CACERTFILE` the authorities are
  those of `TLS_CACERT` in `/etc/ldap/ldap.conf` (or the file of
  `LDAPCONF`), and none without it: the other settings and files of
  `ldap.conf(5)` are not read. `X_TLS_CACERTDIR` adds to them. `localhost`
  must have a certificate for the machine's own name, as with libldap; on
  systems other than Linux it is one for `localhost`.
- `EntryManagerInterface` methods return `()` (upstream returns
  `$this`).
- `Collection` has no `offsetSet()`/`offsetUnset()` in the trait; the
  concrete collection keeps upstream's `\LogicException`s.

All 69 upstream tests are ported.
