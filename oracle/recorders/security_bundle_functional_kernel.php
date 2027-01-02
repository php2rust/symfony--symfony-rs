<?php
// SecurityBundle's functional test kernel (its
// Tests/Functional/app/AppKernel.php) booted as AbstractWebTestCase boots
// it, for one test case (the first argument), on the install of an
// application that requires symfony/framework-bundle,
// symfony/security-bundle and what the shared configuration
// (app/config/framework.yml) needs: symfony/form, symfony/validator,
// symfony/security-csrf, symfony/asset, symfony/browser-kit (the test
// client) and symfony/yaml (lib/upstream_install.php), with the test
// case's own packages. SecurityBundle's own require-dev adds components
// this port has no crate for; they register services these test cases do
// not use.
//
// Test cases (each key names a test class; 'test_case' is the app/
// directory):
// - "MissingUserProviderTest": config.yml, and the response or the
//   exception of testUserProviderIsNeeded()'s request;
// - "AutowiringTypesTest": config.yml without and with debug, and the
//   class of the access decision manager AutowiredServices received;
// - "EventAliasTest": config.yml, and TestSubscriber's calledMethods
//   after testAliasedEvents()'s dispatches;
// - "FirewallEntryPointTest": config_form_login.yml, and the response
//   of its request;
// - "LogoutTest" and "RememberMeCookieTest": their tests as scenarios
//   (below).
//
// A scenario is a test's steps on a client of its own (createClient()
// with the scenario's root config, so a fresh kernel). A step is one of:
// ['request', method, path, parameters, server]; ['cookie', name, value,
// seconds until it expires, path, domain] (a cookie set in the client's
// jar); ['disable_reboot']; ['csrf_set', id, value] and ['csrf_has', id]
// (the CSRF token storage, from a listener of a request to
// /not-existent, as LogoutTest::callInRequestContext() does);
// ['jar_get', name] (whether the jar has the cookie); ['jar_cookie', name]
// (null or the jar's cookie as [path, domain, secure, httpOnly,
// sameSite]); ['expire', name] (the jar's expire()); ['save_cookie', name]
// and ['restore_cookie'] (the jar's cookie, set back later);
// ['change_password'] (UserChangingUserProvider::$changePassword = true,
// which every scenario starts with false, as RememberMeTest::setUp());
// ['login_link', path, user, password] and ['request_link'] (below);
// ['login_user', name, password, roles, firewall] ($client->loginUser());
// ['set_property', service id, property, value] (on the test container's
// service); ['helper_user'] (security.helper's user identifier, or null);
// ['array_user', 'add'|'set', class, name, password, roles] (the
// ArrayUserProvider of security.user.provider.array); ['helper_checks',
// 'service'|'authorization'] (SecurityTest's checks on the helper);
// ['header', name] (the last response's header, or null);
// ['catch_exceptions', bool]; ['cas_mock'] (AccessTokenTest's CAS
// response in a MockHttpClient as the HttpClientInterface service);
// ['ldap_stub'] (JsonLoginLdapTest's stub LDAP adapter, whose query finds
// one entry, as the ExtLdap Adapter service);
// ['submit', button, fields] (the current page's form of the button, with
// the fields set, submitted); ['follow_redirect']; ['text'] (the page's
// normalized text); ['links', text] (the URIs of selectLink(text));
// ['server', params] (setServerParameters()); ['new_client', server]
// (ensureKernelShutdown(), then a new client; earlier clients keep their
// kernel) and ['use_client', index]; ['cache_directive', name];
// ['follow_redirects'] (followRedirects(true)); ['profile_user'] (the
// security collector's user of the profile of the last response);
// ['create_login_link', path, user, password]
// (LoginLinkAuthenticationTest::createLoginLink()), ['link_as_cookie', name]
// and ['cookie_as_link', name, path] (the parts of the link as a
// remember-me cookie, and of the cookie as a link); ['request_link_at',
// path] (the query of the link at another path); ['same_cookie', name]
// (whether the jar's cookie has the saved cookie's value);
// ['profile_authenticated'] and ['access_decisions'] (the security
// collector's isAuthenticated() and number of access decisions);
// ['session_cookie', name, value], ['replaced_token_storage'],
// ['expression_decisions'], ['expression_checks'], ['failing_request',
// path] and ['deny_main_requests'] (SecurityTest's steps, below);
// ['usage_index'] (the session usage index of request_tracker_subscriber's
// last request). A
// kernel that does not boot gives one result: the error chain.
//
// A step can also be a closure that gets the client: what it returns is
// the step's result (the steps only one test has). A scenario's fourth
// entry is the kernel's debug mode, its fifth the env vars ($_ENV) that are
// set while the kernel boots. The OIDC tests need web-token/jwt-library,
// mounted at /jose (JOSE_VENDOR_DIR, as security-http-jws); its classes are
// not recorded, since the port has its own JOSE subset. Where a test's
// result has random parts (state, nonce), the step returns only what is
// stable.
//
// SecurityTest's and IsGrantedTest's own classes (UserWithoutEquatable, the
// controllers, the voter) are declared from the end of their files: the test
// class itself needs PHPUnit, which is not installed.
// (scripts/record.sh security-bundle-functional-kernel)
//
// The checkout is mounted read-only and the kernel writes
// config/reference.php in its project directory, so the recorder copies
// AppKernel.php, config/, templates/ and the test case's directory to
// /tmp/app and loads the kernel from there.
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the root's require-dev reaches them;
// - "extensions": the loaded PHP extensions;
// - "classes": every class PHP declared once the kernels booted and the
//   test's steps ran (lib/declared_classes.php), without the classes of
//   the containers the kernels dumped;
// - "functions": the names of PHP's internal functions;
// - "kernels": per kernel key, getContainerClass(), the services the
//   booted container holds (public, then private) and what the test
//   case's steps gave ("requests": per request [method, path, status,
//   content, location] or [method, path, exception chain as [class,
//   message] pairs]), and per scenario the result of each step (a
//   request: [status, content, location, the response's cookies as
//   [name, value, path, domain, secure, httpOnly, sameSite]]).
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the copied app
// directory ROOT/project, the kernels' var directory ROOT/var.
//
// Output: crates/security-bundle/tests/data/functional/<test class>.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

use Symfony\Bundle\SecurityBundle\Tests\Functional\app\AppKernel;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\Filesystem\Filesystem;

const FUNCTIONAL = '/work/upstream/symfony/security-bundle/Tests/Functional';

// JsonLoginLdapTest::mockLdapAdapter()'s directory, a JSON login, and the
// identifiers whose password was checked against the directory.
$ldapUsersOnly = static fn (string $login, string $password): array => [
    ['ldap_mock'],
    ['request', 'POST', '/login', [], ['CONTENT_TYPE' => 'application/json'], json_encode(['user' => ['login' => $login, 'password' => $password]])],
    ['ldap_checked'],
];

// The tokens of AccessTokenTest and OidcBackChannelLogoutTest.
final class Tokens
{
    private const KEY = ['kty' => 'EC', 'crv' => 'P-256', 'x' => '0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4', 'y' => 'KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo', 'd' => 'iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220'];
    private const DPOP_KEY = ['kty' => 'EC', 'crv' => 'P-256', 'x' => 'WVnRsXoNEpNEzsNLkmDjaEtKkhpcP-KkihslW781L-I', 'y' => '2KbDKglsg62x9FWBk740sp1etkmwoD_Dv416SQG3_mA', 'd' => 'dYp0PmjMg_xzq-J3Srfzpghejc38uVOaoOOHQXgEhpw'];

    public static function claims(): array
    {
        return ['iat' => time() - 1, 'nbf' => time() - 1, 'exp' => time() + 3600, 'iss' => 'https://www.example.com', 'aud' => 'Symfony OIDC', 'sub' => 'e21bf182-1538-406e-8ccb-e25a17aba39f', 'username' => 'dunglas'];
    }

    public static function jws(array $claims, array $header = ['typ' => 'at+jwt'], array $key = self::KEY): string
    {
        $builder = new Jose\Component\Signature\JWSBuilder(new Jose\Component\Core\AlgorithmManager([new Jose\Component\Signature\Algorithm\ES256()]));

        return (new Jose\Component\Signature\Serializer\CompactSerializer())->serialize($builder->withPayload(json_encode($claims))->addSignature(new Jose\Component\Core\JWK($key), [...$header, 'alg' => 'ES256'])->build());
    }

    // The headers of a GET request to http://localhost/foo with a token bound
    // to the DPoP key and its proof.
    public static function dpopServer(string $scheme): array
    {
        $key = new Jose\Component\Core\JWK(self::DPOP_KEY);
        $token = self::jws(self::claims() + ['cnf' => ['jkt' => $key->toPublic()->thumbprint('sha256')]]);
        $proof = self::jws([
            'jti' => bin2hex(random_bytes(16)),
            'htm' => 'GET',
            'htu' => 'http://localhost/foo',
            'iat' => time(),
            'ath' => rtrim(strtr(base64_encode(hash('sha256', $token, true)), '+/', '-_'), '='),
        ], ['typ' => 'dpop+jwt', 'jwk' => $key->toPublic()->all()], self::DPOP_KEY);

        return ['HTTP_AUTHORIZATION' => $scheme.' '.$token, 'HTTP_DPOP' => $proof];
    }

    public static function logoutToken(string $sid): string
    {
        return self::jws([
            'iss' => 'https://accounts.example.com',
            'aud' => 'client_id',
            'iat' => time(),
            'exp' => time() + 120,
            'jti' => bin2hex(random_bytes(8)),
            'events' => [Symfony\Component\Security\Http\Oidc\OidcLogoutToken::EVENT => new stdClass()],
            'sid' => $sid,
        ], ['kid' => 'signing-key', 'typ' => 'logout+jwt']);
    }

    // The mockProvider() of OidcLoginRouteLoaderTest and
    // OidcBackChannelLogoutTest.
    public static function provider($client, array $tokenResponse = [], int $status = 200): void
    {
        $client->getContainer()->set(Symfony\Contracts\HttpClient\HttpClientInterface::class, new Symfony\Component\HttpClient\MockHttpClient(static function (string $method, string $url) use ($tokenResponse, $status) {
            if (str_contains($url, '/.well-known/openid-configuration')) {
                return new Symfony\Component\HttpClient\Response\JsonMockResponse([
                    'issuer' => 'https://accounts.example.com',
                    'authorization_endpoint' => 'https://accounts.example.com/authorize',
                    'token_endpoint' => 'https://accounts.example.com/token',
                    'userinfo_endpoint' => 'https://accounts.example.com/userinfo',
                    'jwks_uri' => 'https://accounts.example.com/jwks',
                ]);
            }
            if (str_ends_with($url, '/jwks')) {
                return new Symfony\Component\HttpClient\Response\JsonMockResponse(['keys' => [array_diff_key(self::KEY, ['d' => 1]) + ['kid' => 'signing-key', 'use' => 'sig', 'alg' => 'ES256']]]);
            }

            return new Symfony\Component\HttpClient\Response\JsonMockResponse($tokenResponse, ['http_code' => $status]);
        }));
    }
}

$cases = [
    'MissingUserProviderTest' => [
        'test_case' => 'MissingUserProvider',
        'kernels' => ['config.yml' => ['config.yml', false]],
        'requests' => [['GET', '/', ['PHP_AUTH_USER' => 'username', 'PHP_AUTH_PW' => 'pa$$word']]],
    ],
    'AutowiringTypesTest' => [
        'test_case' => 'AutowiringTypes',
        'kernels' => ['config.yml' => ['config.yml', false], 'config.yml debug' => ['config.yml', true]],
        'autowired' => true,
    ],
    'EventAliasTest' => [
        'test_case' => 'AliasedEvents',
        'kernels' => ['config.yml' => ['config.yml', false]],
        'aliased_events' => true,
    ],
    'FirewallEntryPointTest' => [
        'test_case' => 'FirewallEntryPoint',
        'kernels' => ['config_form_login.yml' => ['config_form_login.yml', false], 'config_entry_point_path.yml' => ['config_entry_point_path.yml', false]],
        'requests' => [['GET', '/secure/resource', []]],
    ],
    'LogoutTest' => [
        'scenarios' => [
            'testCsrfTokensAreClearedOnLogout' => ['LogoutWithoutSessionInvalidation', 'config.yml', [
                ['disable_reboot'],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['csrf_set', 'foo', 'bar'],
                ['request', 'GET', '/logout', [], []],
                ['csrf_has', 'foo'],
            ]],
            'testAccessControlDoesNotApplyOnLogout' => ['Logout', 'config_access.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/logout', [], []],
            ]],
            'testCookieClearingOnLogout' => ['Logout', 'config_cookie_clearing.yml', [
                ['cookie', 'flavor', 'chocolate', 86400, null, 'localhost'],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/logout', [], []],
                ['jar_get', 'flavor'],
            ]],
            'testEnabledCsrf' => ['Logout', 'config_csrf_enabled.yml', [
                ['cookie', 'flavor', 'chocolate', 86400, null, 'somedomain'],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/logout', [], []],
            ]],
            'testCookieClearingOnLogoutWithoutTarget' => ['Logout', 'config_without_target.yml', [
                ['cookie', 'flavor', 'chocolate', 86400, null, 'localhost'],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/logout-without-target', [], []],
                ['header', 'Clear-Site-Data'],
                ['jar_get', 'flavor'],
            ]],
            'testTheCsrfTokenManagerOfTheFirewallMintsTheLogoutToken' => ['Logout', 'config_csrf_custom_manager.yml', $minted = [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                static fn ($client) => $client->getContainer()->get('test.service_container')->get('security.csrf.token_manager')->getToken('logout')->getValue(),
                ['request', 'GET', '/logout?_csrf_token=a-token-no-other-manager-mints', [], []],
            ]],
            'testTheCsrfTokenManagerOfTheFirewallWinsOverStatelessTokenIds' => ['Logout', 'config_csrf_custom_manager_stateless.yml', $minted],
            'testTheLogoutFormHelperBuildsAFormTheListenerAccepts' => ['StandardFormLogin', 'logout_csrf.yml', [
                ...$authenticated = [
                    ['follow_redirects'],
                    ['request', 'GET', '/login', [], []],
                    ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']],
                    ['follow_redirects', false],
                ],
                static function ($client) {
                    $client->request('GET', '/logout-form');

                    return $client->getResponse()->getStatusCode();
                },
                ['submit', 'logout', []],
            ]],
            'testTheLogoutButtonPostsAFormTheListenerAccepts' => ['StandardFormLogin', 'logout_csrf.yml', [
                ...$authenticated,
                static function ($client) {
                    $client->request('GET', '/logout-button');

                    return $client->getResponse()->getStatusCode();
                },
                ['csrf_controller'],
                ['submit', 'Log out', []],
            ]],
            'testLoggingOutWithoutTheTokenTheFormCarriesIsDenied' => ['StandardFormLogin', 'logout_csrf.yml', [
                ...$authenticated,
                static function ($client) {
                    $client->request('POST', '/logout');

                    return $client->getResponse()->getStatusCode();
                },
            ]],
            'testTheLogoutPathCannotBeFollowedAsALinkWhenTheRouteIsPostOnly' => ['StandardFormLogin', 'logout_csrf.yml', [
                ...$authenticated,
                static function ($client) {
                    $client->request('GET', '/logout');

                    return $client->getResponse()->getStatusCode();
                },
            ]],
            'testTheProfilerCollectsALogoutFormTheListenerAcceptsWhenTheRouteIsPostOnly' => ['StandardFormLogin', 'logout_csrf.yml', [
                ...$authenticated,
                static function ($client) {
                    $client->request('GET', '/profile');
                    $form = $client->getProfile()->getCollector('security')->getLogoutForm();
                    $client->request('POST', $form['action'], $form['fields']);

                    return [(string) $form['action'], json_encode($form['csrf_field_attr']), implode(',', array_keys($form['fields'])), (string) $client->getResponse()->getStatusCode(), $client->getResponse()->headers->get('location')];
                },
            ]],
        ],
        'requires' => ['symfony/twig-bundle', 'symfony/expression-language', 'symfony/css-selector'],
    ],
    'RememberMeCookieTest' => [
        'scenarios' => [
            'testSessionRememberMeSecureCookieFlagAuto https' => ['RememberMeCookie', 'config.yml', [
                ['request', 'POST', '/login', ['_username' => 'test', '_password' => 'test'], ['HTTPS' => 1]],
            ]],
            'testSessionRememberMeSecureCookieFlagAuto http' => ['RememberMeCookie', 'config.yml', [
                ['request', 'POST', '/login', ['_username' => 'test', '_password' => 'test'], ['HTTPS' => 0]],
            ]],
            'testRememberMeCookieDefaults https' => ['RememberMeCookie', 'config_defaults.yml', [
                ['request', 'POST', '/login', ['_username' => 'test', '_password' => 'test'], ['HTTPS' => 1]],
            ]],
            'testRememberMeCookieDefaults http' => ['RememberMeCookie', 'config_defaults.yml', [
                ['request', 'POST', '/login', ['_username' => 'test', '_password' => 'test'], ['HTTPS' => 0]],
            ]],
        ],
    ],
    'JsonLoginTest' => [
        'requires' => ['symfony/serializer'],
        'scenarios' => [
            'testDefaultJsonLoginSuccess' => ['JsonLogin', 'config.yml', [
                ['request', 'POST', '/chk', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "dunglas", "password": "foo"}}'],
            ]],
            'testDefaultJsonLoginFailure' => ['JsonLogin', 'config.yml', [
                ['request', 'POST', '/chk', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "dunglas", "password": "bad"}}'],
            ]],
            'testCustomJsonLoginSuccess' => ['JsonLogin', 'custom_handlers.yml', [
                ['request', 'POST', '/chk', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "dunglas", "password": "foo"}}'],
            ]],
            'testCustomJsonLoginFailure' => ['JsonLogin', 'custom_handlers.yml', [
                ['request', 'POST', '/chk', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "dunglas", "password": "bad"}}'],
            ]],
        ],
    ],
    'LoginLinkAuthenticationTest' => [
        'scenarios' => [
            'testLoginLinkSuccess' => ['LoginLink', 'config.yml', [
                ['login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
                ['request_link'],
                ['request_link'],
            ], true],
            'testLoginLinkIsNotAcceptedAsRememberMeCookie' => ['LoginLink', 'remember_me.yml', [
                ['create_login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['link_as_cookie', 'REMEMBERME'],
                ['request', 'GET', '/profile', [], []],
            ]],
            'testRememberMeCookieIsNotAcceptedAsLoginLink' => ['LoginLink', 'remember_me.yml', [
                ['create_login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
                ['jar_get', 'REMEMBERME'],
                ['cookie_as_link', 'REMEMBERME', '/login-link-check'],
                ['request', 'GET', '/account', [], []],
            ]],
            'testLoginLinkIsNotAcceptedByTheFirewallOfAnotherUserProvider' => ['LoginLink', 'two_user_providers.yml', [
                ['login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link_at', '/admin/login-link-check'],
                ['request', 'GET', '/admin/account', [], []],
                ['login_link', '/admin/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
                ['request', 'GET', '/admin/account', [], []],
            ]],
            'testLoginLinkExpiresWithTheClock' => ['LoginLink', 'config.yml', [
                ['mock_time', '2037-01-01 00:00:00 UTC'],
                ['login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
                ['mock_time', '+11 minutes'],
                ['request_link'],
            ]],
            'testUsedLoginLinksAreForgottenWhenTheKernelIsShutDown' => ['LoginLink', 'config.yml', [
                ['mock_time', '2037-01-01 00:00:00 UTC'],
                ['login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
                ['request_link'],
                ['new_client', []],
                ['login_link', '/get-login-link', 'weaverryan', 'foo'],
                ['request_link'],
            ]],
        ],
    ],
    'PreAuthenticatedTest' => [
        'scenarios' => array_combine(
            ['testSessionAloneDoesNotAuthenticate #0', 'testSessionAloneDoesNotAuthenticate #1', 'testSessionAloneDoesNotAuthenticate #2', 'testSessionAloneDoesNotAuthenticate #3'],
            array_map(static fn (string $firewall, array $credentials): array => ['PreAuthenticated', 'config.yml', [
                ['request', 'GET', '/'.$firewall.'/profile', [], $credentials],
                ['request', 'GET', '/'.$firewall.'/profile', [], []],
            ]], ['x509', 'x509_lazy', 'remote_user', 'remote_user_lazy'], [['SSL_CLIENT_S_DN_CN' => 'alice'], ['SSL_CLIENT_S_DN_CN' => 'alice'], ['REMOTE_USER' => 'alice'], ['REMOTE_USER' => 'alice']]),
        ),
    ],
    'RememberMeTest' => [
        'requires' => ['symfony/expression-language'],
        'scenarios' => [
            'testRememberMe #0' => ['RememberMe', ['config.yml', 'config_session.yml'], $rememberMe = [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/profile', [], []],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/profile', [], []],
                ['request', 'GET', '/logout', [], []],
                ['jar_get', 'REMEMBERME'],
            ]],
            'testRememberMe #1' => ['RememberMe', ['config.yml', 'config_persistent.yml'], $rememberMe],
            'testAnonymousRequestLeavesTheDependenciesOfAuthenticatorsAndVotersUninitialized #0' => ['RememberMe', ['config.yml', 'config_session.yml'], $anonymous = [
                ['request', 'GET', '/profile', [], []],
                static function ($client) {
                    $container = $client->getContainer()->get('test.service_container');

                    return array_map(static function ($id, $property) use ($container) {
                        $service = $container->get($id);
                        $dependency = (new ReflectionProperty($service, $property))->getValue($service);

                        return (new ReflectionClass($dependency))->isUninitializedLazyObject($dependency);
                    }, ['security.authenticator.remember_me.default', 'security.access.expression_voter'], ['rememberMeHandler', 'expressionLanguage']);
                },
            ]],
            'testAnonymousRequestLeavesTheDependenciesOfAuthenticatorsAndVotersUninitialized #1' => ['RememberMe', ['config.yml', 'config_persistent.yml'], $anonymous],
            'testRememberMeCookieExpiresWithTheClock' => ['RememberMe', ['config.yml', 'config_session.yml'], [
                ['mock_time', '2037-01-01 00:00:00 UTC'],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/profile', [], []],
                ['mock_time', '+1 year +1 day'],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/profile', [], []],
            ]],
            'testUserChangeClearsCookie' => ['RememberMe', 'clear_on_change_config.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['save_cookie', 'REMEMBERME'],
                ['change_password'],
                ['request', 'GET', '/profile', [], []],
                ['jar_get', 'REMEMBERME'],
                ['restore_cookie'],
                ['request', 'GET', '/profile', [], []],
            ]],
            'testUserChangeInvalidatesRememberMeCookie #0' => ['RememberMe', 'clear_on_change_config.yml', $invalidates = [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['jar_get', 'REMEMBERME'],
                ['expire', 'MOCKSESSID'],
                ['change_password'],
                ['request', 'GET', '/profile', [], []],
                ['jar_get', 'REMEMBERME'],
            ]],
            'testUserChangeInvalidatesRememberMeCookie #1' => ['RememberMe', 'clear_on_change_persistent_config.yml', $invalidates],
            'testUserChangeInvalidatesRememberMeCookie #2' => ['RememberMe', 'clear_on_change_explicit_persistent_config.yml', $invalidates],
            'testSessionLessRememberMeLogout' => ['RememberMe', 'stateless_config.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['expire', session_name()],
                ['jar_cookie', 'REMEMBERME'],
                ['request', 'GET', '/logout', [], []],
                ['jar_get', 'REMEMBERME'],
            ]],
            'testRememberMeTokenIsRefusedByTheFirewallOfAnotherUserProvider' => ['RememberMe', 'two_user_providers_persistent_config.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['jar_get', 'REMEMBERME'],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/admin/profile', [], []],
            ]],
            'testRememberMeUsesTheProviderThatAuthenticatedTheUser #0' => ['RememberMe', 'two_user_providers_firewalls_persistent_config.yml', $providers = [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['jar_get', 'REMEMBERME'],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/profile', [], []],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/admin/profile', [], []],
            ]],
            'testRememberMeUsesTheProviderThatAuthenticatedTheUser #1' => ['RememberMe', 'two_user_providers_firewalls_signature_config.yml', $providers],
            'testRememberMeUsesTheProviderThatAuthenticatedTheUser #2' => ['RememberMe', 'two_user_providers_single_persistent_config.yml', $providers],
            'testRememberMeUsesTheProviderThatAuthenticatedTheUser #3' => ['RememberMe', 'two_user_providers_single_signature_config.yml', $providers],
            'testRememberMeUsesTheProviderThatAuthenticatedTheUser #4' => ['RememberMe', 'two_user_providers_http_basic_config.yml', $providers],
            'testLogoutOnAnotherFirewallOfTheContextClearsCookie' => ['RememberMe', 'shared_context_logout_config.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['jar_get', 'REMEMBERME'],
                ['request', 'GET', '/admin/logout', [], []],
                ['jar_get', 'REMEMBERME'],
                ['request', 'GET', '/profile', [], []],
            ]],
            'testUserChangeOnAnotherFirewallOfTheContextClearsCookie' => ['RememberMe', 'shared_context_clear_on_change_config.yml', [
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['jar_get', 'REMEMBERME'],
                ['change_password'],
                ['request', 'GET', '/profile', [], []],
                ['jar_get', 'REMEMBERME'],
            ]],
            'testStatelessRouteDoesNotUseSession' => ['RememberMe', ['config.yml', 'config_session.yml'], [
                ['catch_exceptions', false],
                ['request', 'GET', '/stateless', [], []],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['request', 'GET', '/stateless', [], []],
            ], true],
            'testProfilerDoesNotTriggerLazyFirewallOnStatelessRoute' => ['RememberMe', 'lazy_config.yml', [
                ['catch_exceptions', false],
                ['request', 'POST', '/login', ['_username' => 'johannes', '_password' => 'test'], []],
                ['save_cookie', 'default_auth_profile_token'],
                ['request', 'GET', '/stateless', [], []],
                ['same_cookie', 'default_auth_profile_token'],
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', '/stateless', [], []],
                ['profile_authenticated'],
                ['same_cookie', 'default_auth_profile_token'],
                ['request', 'GET', '/profile', [], []],
            ], true],
        ],
    ],
    'SecurityTest' => [
        'requires' => ['symfony/twig-bundle', 'symfony/expression-language'],
        'scenarios' => [
            'testTokenStorageCanBeReplacedByOneWithoutUsageTracking' => ['SecurityHelper', 'config.yml', [['replaced_token_storage']]],
            'testLoginFromStatelessFirewallChangesTheSessionId' => ['SecurityHelper', 'config.yml', [
                ['session_cookie', 'foo', 'bar'],
                ['set_property', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ForceLoginController', 'firewallName', 'main'],
                ['request', 'GET', '/stateless/force-login', [], ['PHP_AUTH_USER' => 'chalasr', 'PHP_AUTH_PW' => 'the-password']],
                ['same_cookie', 'MOCKSESSID'],
                ['request', 'GET', '/main/logged-in', [], []],
            ]],
            'testExpressionsDecideForTheTokenPassedToTheAccessDecisionManager' => ['SecurityHelper', 'config.yml', [['expression_decisions'], ['expression_checks']]],
            'testProfileListsOnlyTheAccessDecisionsOfItsRequest' => ['StandardFormLogin', 'base_config.yml', [
                ['disable_reboot'],
                ['request', 'GET', '/profile', [], []],
                ['access_decisions'],
                ['request', 'GET', '/profile', [], []],
                ['access_decisions'],
            ], true],
            'testFirewallOfAnUnfinishedRequestDoesNotHandleTheExceptionsOfLaterRequests #0' => ['StandardFormLogin', 'base_config.yml', $unfinished = [
                ['disable_reboot'],
                ['failing_request', '/secure-but-not-covered-by-access-control'],
                ['deny_main_requests'],
                ['request', 'GET', '/login', [], []],
            ]],
            'testFirewallOfAnUnfinishedRequestDoesNotHandleTheExceptionsOfLaterRequests #1' => ['StandardFormLogin', 'base_config.yml', $unfinished, true],
            'testServiceIsFunctional' => ['SecurityHelper', 'config.yml', [['helper_checks', 'service']]],
            'testUserAuthorizationChecker' => ['SecurityHelper', 'config.yml', [['helper_checks', 'authorization']]],
            'testUserWillBeMarkedAsChangedIfRolesHasChanged #0' => ['AbstractTokenCompareRoles', 'config.yml', [
                ['disable_reboot'],
                ['array_user', 'add', 'InMemoryUser', 'user1', 'test', ['ROLE_ADMIN']],
                ['request', 'POST', '/login', ['_username' => 'user1', '_password' => 'test'], []],
                ['request', 'GET', '/admin', [], []],
                ['array_user', 'set', 'InMemoryUser', 'user1', 'test', ['ROLE_USER']],
                ['request', 'GET', '/admin', [], []],
            ]],
            'testUserWillBeMarkedAsChangedIfRolesHasChanged #1' => ['AbstractTokenCompareRoles', 'config.yml', [
                ['disable_reboot'],
                ['array_user', 'add', 'UserWithoutEquatable', 'user1', 'test', ['ROLE_ADMIN']],
                ['request', 'POST', '/login', ['_username' => 'user1', '_password' => 'test'], []],
                ['request', 'GET', '/admin', [], []],
                ['array_user', 'set', 'UserWithoutEquatable', 'user1', 'test', ['ROLE_USER']],
                ['request', 'GET', '/admin', [], []],
            ]],
            'testLogin #0' => ['SecurityHelper', 'config.yml', [
                ['set_property', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ForceLoginController', 'authenticator', 'form_login'],
                ['request', 'GET', '/main/force-login', [], []],
                ['helper_user'],
            ]],
            'testLogin #1' => ['SecurityHelper', 'config.yml', [
                ['set_property', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ForceLoginController', 'authenticator', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AuthenticatorBundle\\ApiAuthenticator'],
                ['request', 'GET', '/main/force-login', [], []],
                ['helper_user'],
            ]],
            'testLoginBetweenStatefulFirewalls' => ['SecurityHelper', 'config.yml', [
                ['login_user', 'no-role-username', 'the-password', [], 'main'],
                ['set_property', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ForceLoginController', 'firewallName', 'second'],
                ['request', 'GET', '/main/force-login', [], []],
                ['request', 'GET', '/second/logged-in', [], []],
                ['request', 'GET', '/main/logged-in', [], []],
            ]],
            'testLogout' => ['SecurityHelper', 'config.yml', [
                ['login_user', 'chalasr', 'the-password', ['ROLE_FOO'], 'main'],
                ['request', 'GET', '/main/force-logout', [], []],
                ['helper_user'],
            ], true],
            'testLogoutWithCsrf' => ['SecurityHelper', 'config_logout_csrf.yml', [
                ['login_user', 'chalasr', 'the-password', ['ROLE_FOO'], 'main'],
                ['csrf_set', 'logout', 'bar'],
                ['set_property', 'Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LogoutController', 'checkCsrf', true],
                ['request', 'GET', '/main/force-logout', ['_csrf_token' => 'bar'], []],
                ['helper_user'],
            ], true],
            'testLogoutBypassCsrf' => ['SecurityHelper', 'config_logout_csrf.yml', [
                ['login_user', 'chalasr', 'the-password', ['ROLE_FOO'], 'main'],
                ['request', 'GET', '/main/force-logout', [], []],
                ['helper_user'],
            ]],
        ],
    ],
    'FormLoginTest' => (static function (): array {
        $login = static fn (array $fields): array => [['request', 'GET', '/login', [], []], ['submit', 'login', $fields]];
        $scenarios = [];
        foreach (['base_config.yml', 'routes_as_path.yml'] as $i => $config) {
            $scenarios['testFormLogin #'.$i] = ['StandardFormLogin', $config, [...$login(['_username' => 'johannes', '_password' => 'test']), ['follow_redirect'], ['text']]];
            $scenarios['testFormLogout #'.$i] = ['StandardFormLogin', $config, [...$login(['_username' => 'johannes', '_password' => 'test']), ['follow_redirect'], ['text'], ['links', 'Log out']]];
            $scenarios['testFormLoginWithCustomTargetPath #'.$i] = ['StandardFormLogin', $config, [...$login(['_username' => 'johannes', '_password' => 'test', '_target_path' => '/foo']), ['follow_redirect'], ['text']]];
            $scenarios['testFormLoginRedirectsToProtectedResourceAfterLogin #'.$i] = ['StandardFormLogin', $config, [
                ['request', 'GET', '/protected_resource', [], []],
                ['follow_redirect'],
                ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']],
                ['follow_redirect'],
                ['text'],
            ]];
        }
        $throttling = [];
        foreach ([['johannes', 'wrong'], ['johannes', 'also_wrong'], ['wrong', 'wrong'], ['johannes', 'wrong_again']] as [$username, $password]) {
            array_push($throttling, ...$login(['_username' => $username, '_password' => $password]), ...[['follow_redirect'], ['text']]);
        }
        $scenarios['testLoginThrottling'] = ['StandardFormLogin', 'login_throttling.yml', $throttling];
        $scenarios['testAuthenticationTimeIsRecordedAndSurvivesTheSession'] = ['StandardFormLogin', 'base_config.yml', [
            ...$login(['_username' => 'johannes', '_password' => 'test']),
            ['follow_redirect'],
            ['request', 'GET', '/profile', [], []],
            static function ($client) {
                $container = $client->getContainer()->get('test.service_container');
                $proofs = $container->get('security.token_storage')->getToken()->getAuthenticationProofs();
                $trustResolver = $container->get('security.authentication.trust_resolver');

                return [
                    ($proofs[Symfony\Component\Security\Core\Authentication\AuthenticationMethod::PASSWORD] ?? 0) >= time() - 60,
                    $container->get('security.authorization_checker')->isGranted('IS_AUTHENTICATED_RECENTLY'),
                    (new ReflectionProperty($trustResolver, 'clock'))->getValue($trustResolver) instanceof Psr\Clock\ClockInterface,
                ];
            },
        ]];
        $outdated = [
            ['login_user', 'johannes', 'test', ['ROLE_USER'], 'default'],
            ['request', 'GET', '/protected_resource', [], []],
        ];
        $scenarios['testAnOutdatedAuthenticationStartsAReAuthenticationOnTheLoginForm'] = ['StandardFormLogin', 're_authentication.yml', [
            ...$outdated,
            ['session_get', '_security.re_authentication_attribute'],
            ['session_get', '_security.default.target_path'],
            ['follow_redirect'],
            ['form_value', 'login', '_username'],
        ]];
        $scenarios['testAReAuthenticationSendsTheUserBackToTheDeniedResource'] = ['StandardFormLogin', 're_authentication.yml', [
            ...$outdated,
            ['follow_redirect'],
            ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']],
            ['follow_redirect'],
            ['session_get', '_security.re_authentication_attribute'],
        ]];
        $scenarios['testTheTargetPathOfTheLoginFormWinsOverTheDeniedResource'] = ['StandardFormLogin', 're_authentication.yml', [
            ...$outdated,
            ['follow_redirect'],
            ['submit', 'login', ['_username' => 'johannes', '_password' => 'test', '_target_path' => '/profile']],
        ]];
        foreach (['fully' => '/profile', 'recently' => '/protected_resource'] as $set => $path) {
            $scenarios['testARememberedUserConfirmsTheirPasswordToReachADeniedResource '.$set] = ['StandardFormLogin', ['re_authentication.yml', 'remember_me.yml'], [
                ...$login(['_username' => 'johannes', '_password' => 'test']),
                ['expire', 'MOCKSESSID'],
                ['request', 'GET', $path, [], []],
                ['token_class'],
                ['session_get', '_security.re_authentication_attribute'],
                ['follow_redirect'],
                ['form_value', 'login', '_username'],
                ['submit', 'login', ['_password' => 'test']],
                ['follow_redirect'],
                ['token_class'],
            ]];
        }
        $scenarios['testLoginThrottlingDispatchesRateLimitExceededEvent'] = ['StandardFormLogin', 'login_throttling.yml', [
            ...$login(['_username' => 'johannes', '_password' => 'wrong']),
            ...$login(['_username' => 'johannes', '_password' => 'also_wrong']),
            static function ($client) {
                $events = $client->getContainer()->get('app.rate_limit_exceeded_collector')->events;

                return [(string) count($events), $events[0]->getLimiterName(), var_export($events[0]->getKey(), true), var_export($events[0]->getRateLimit()->isAccepted(), true)];
            },
        ]];

        return ['requires' => ['symfony/twig-bundle', 'symfony/expression-language', 'symfony/rate-limiter', 'symfony/lock'], 'scenarios' => $scenarios];
    })(),
    'CsrfFormLoginTest' => (static function (): array {
        $login = static fn (array $fields): array => [['request', 'GET', '/login', [], []], ['submit', 'login', $fields]];
        $credentials = ['user_login[username]' => 'johannes', 'user_login[password]' => 'test'];
        $scenarios = [];
        foreach (['config.yml', 'routes_as_path.yml'] as $i => $config) {
            $scenarios['testFormLoginAndLogoutWithCsrfTokens #'.$i] = ['CsrfFormLogin', $config, [
                ['csrf_set', 'foo', 'bar'],
                ...$login($credentials),
                ['follow_redirect'], ['text'], ['links', 'Log out'],
                ['click', 'Log out', 0],
                ['csrf_has', 'foo'],
            ]];
            $scenarios['testFormLoginWithInvalidCsrfToken #'.$i] = ['CsrfFormLogin', $config, [
                ['csrf_set', 'foo', 'bar'],
                ...$login([...$credentials, 'user_login[_token]' => '']),
                ['follow_redirect'], ['text'],
                ['csrf_has', 'foo'],
            ]];
            $scenarios['testFormLoginWithCustomTargetPath #'.$i] = ['CsrfFormLogin', $config, [
                ...$login([...$credentials, 'user_login[_target_path]' => '/foo']),
                ['follow_redirect'], ['text'],
            ]];
            $scenarios['testFormLoginRedirectsToProtectedResourceAfterLogin #'.$i] = ['CsrfFormLogin', $config, [
                ['request', 'GET', '/protected-resource', [], []],
                ['follow_redirect'],
                ['submit', 'login', $credentials],
                ['follow_redirect'], ['text'],
            ]];
        }

        return ['requires' => ['symfony/twig-bundle'], 'scenarios' => $scenarios];
    })(),
    'LocalizedRoutesAsPathTest' => (static function (): array {
        $scenarios = [];
        foreach (['en', 'de'] as $i => $locale) {
            $scenarios['testLoginLogoutProcedure #'.$i] = ['StandardFormLogin', 'localized_routes.yml', [
                ['request', 'GET', '/'.$locale.'/login', [], []],
                ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']],
                ['follow_redirect'], ['text'],
                ['request', 'GET', '/'.$locale.'/logout', [], []],
                ['follow_redirect'], ['text'],
            ]];
            $scenarios['testLoginFailureWithLocalizedFailurePath #'.$i] = ['StandardFormLogin', 'localized_form_failure_handler.yml', [
                ['request', 'GET', '/'.$locale.'/login', [], []],
                ['submit', 'login', ['_username' => 'johannes', '_password' => 'foobar']],
            ]];
            $scenarios['testAccessRestrictedResource #'.$i] = ['StandardFormLogin', 'localized_routes.yml', [['request', 'GET', '/'.$locale.'/secure/', [], []]]];
            $scenarios['testAccessRestrictedResourceWithForward #'.$i] = ['StandardFormLogin', 'localized_routes_with_forward.yml', [['request', 'GET', '/'.$locale.'/secure/', [], []]]];
        }

        return ['requires' => ['symfony/twig-bundle', 'symfony/expression-language'], 'scenarios' => $scenarios];
    })(),
    'SwitchUserTest' => (static function (): array {
        $authenticated = static fn (string $username): array => [
            ['follow_redirects'],
            ['request', 'GET', '/login', [], []],
            ['submit', 'login', ['_username' => $username, '_password' => 'test']],
        ];
        $scenarios = [];
        foreach ([
            'unauthorized_user_cannot_switch' => ['user_cannot_switch_1', 'user_cannot_switch_1'],
            'authorized_user_can_switch' => ['user_can_switch', 'user_cannot_switch_1'],
            'authorized_user_cannot_switch_to_non_existent' => ['user_can_switch', 'user_does_not_exist'],
            'authorized_user_can_switch_to_himself' => ['user_can_switch', 'user_can_switch'],
        ] as $set => [$original, $target]) {
            $scenarios['testSwitchUser '.$set] = ['StandardFormLogin', 'switchuser.yml', [
                ...$authenticated($original),
                ['request', 'GET', '/profile?_switch_user='.$target, [], []],
                ['profile_user'],
            ]];
        }
        $scenarios['testSwitchedUserCanSwitchToOther'] = ['StandardFormLogin', 'switchuser.yml', [
            ...$authenticated('user_can_switch'),
            ['request', 'GET', '/profile?_switch_user=user_cannot_switch_1', [], []],
            ['request', 'GET', '/profile?_switch_user=user_cannot_switch_2', [], []],
            ['profile_user'],
        ]];
        $scenarios['testSwitchedUserExit'] = ['StandardFormLogin', 'switchuser.yml', [
            ...$authenticated('user_can_switch'),
            ['request', 'GET', '/profile?_switch_user=user_cannot_switch_1', [], []],
            ['request', 'GET', '/profile?_switch_user=_exit', [], []],
            ['profile_user'],
        ]];
        $scenarios['testSwitchUserStateless'] = ['JsonLogin', 'switchuser_stateless.yml', [
            ['request', 'POST', '/chk', [], ['HTTP_X_SWITCH_USER' => 'dunglas', 'CONTENT_TYPE' => 'application/json'], '{"user": {"login": "user_can_switch", "password": "test"}}'],
            ['profile_user'],
        ]];

        $status = static fn (string $method, string $path, array $parameters = []): Closure => static function ($client) use ($method, $path, $parameters) {
            $client->request($method, $path, $parameters);

            return $client->getResponse()->getStatusCode();
        };
        $submit = static fn (string $button, array $fields = []): Closure => static function ($client) use ($button, $fields) {
            $client->submit($client->getCrawler()->selectButton($button)->form($fields));

            return $client->getResponse()->getStatusCode();
        };
        $link = static function ($client) {
            $client->request('GET', '/impersonation-link');
            $client->request('POST', trim($client->getResponse()->getContent()));

            return $client->getResponse()->getStatusCode();
        };
        $exitPath = static fn ($client) => preg_replace('/(_csrf_token=)[^&]+/', '$1TOKEN', $client->getProfile()->getCollector('security')->getImpersonationExitPath());
        $target = ['_switch_user' => 'user_cannot_switch_1'];
        foreach ([
            'testSwitchUserViaPostOnlyRouteRejectsGet' => ['switchuser_path.yml', [$status('GET', '/switch-user?_switch_user=user_cannot_switch_1')]],
            'testSwitchUserViaPostOnlyRoute' => ['switchuser_path.yml', [$status('POST', '/switch-user', $target), ['profile_user']]],
            'testSwitchUserViaPathWithoutCsrfTokenIsDenied' => ['switchuser_csrf.yml', [$status('POST', '/switch-user', $target), ['profile_user']]],
            'testSwitchUserViaPathWithValidCsrfToken' => ['switchuser_csrf.yml', [$status('GET', '/impersonation-form'), $submit('switch', $target), ['profile_user']]],
            'testExitImpersonationPathTargetsTheConfiguredPath' => ['switchuser_path.yml', [$status('POST', '/switch-user', $target + ['_target_path' => '/profile']), $exitPath]],
            'testExitImpersonationPathCarriesACsrfToken' => ['switchuser_csrf.yml', [$status('GET', '/impersonation-form'), $submit('switch', $target), $exitPath, static function ($client) {
                $client->request('POST', $client->getProfile()->getCollector('security')->getImpersonationExitPath());

                return $client->getResponse()->getStatusCode();
            }, ['profile_user']]],
            'testImpersonationPathCarriesACsrfToken' => ['switchuser_csrf.yml', [$link, ['profile_user']]],
            'testImpersonationPathCarriesATokenOfTheCsrfTokenManagerOfTheFirewall' => ['switchuser_csrf_custom_manager.yml', [$link, ['profile_user']]],
            'testTheImpersonationFormHelperBuildsAFormTheListenerAccepts' => ['switchuser_csrf_custom_manager.yml', [$status('GET', '/impersonation-form-helper'), $submit('switch'), ['profile_user']]],
            'testTheExitFormHelperBuildsAFormTheListenerAccepts' => ['switchuser_csrf_custom_manager.yml', [$status('GET', '/impersonation-form-helper'), $submit('switch'), $submit('exit'), ['profile_user']]],
            'testTheImpersonationButtonsPostFormsTheListenerAccepts' => ['switchuser_csrf_custom_manager.yml', [
                $status('GET', '/impersonation-button'),
                static fn ($client) => count($client->getCrawler()->selectButton('Exit impersonation')),
                ['csrf_controller'],
                $submit('Impersonate'),
                ['profile_user'],
                $submit('Exit impersonation'),
                ['profile_user'],
            ]],
        ] as $name => [$config, $steps]) {
            $scenarios[$name] = ['StandardFormLogin', $config, [...$authenticated('user_can_switch'), ...$steps]];
        }

        return ['requires' => ['symfony/twig-bundle', 'symfony/expression-language', 'symfony/serializer', 'symfony/css-selector'], 'scenarios' => $scenarios];
    })(),
    'AuthenticationCommencingTest' => [
        'requires' => ['symfony/twig-bundle', 'symfony/expression-language'],
        'scenarios' => [
            'testAuthenticationIsCommencingIfAccessDeniedExceptionIsWrapped' => ['StandardFormLogin', 'base_config.yml', [['request', 'GET', '/secure-but-not-covered-by-access-control', [], []]]],
        ],
    ],
    'SecurityRoutingIntegrationTest' => (static function (): array {
        $get = static fn (string $path): array => ['request', 'GET', $path, [], []];
        $login = [['request', 'GET', '/login', [], []], ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']]];
        $scenarios = [];
        foreach (['base_config.yml', 'routes_as_path.yml'] as $i => $config) {
            $scenarios['testRoutingErrorIsNotExposedForProtectedResourceWhenAnonymous #'.$i] = ['StandardFormLogin', $config, [$get('/protected_resource')]];
            $scenarios['testRoutingErrorIsExposedWhenNotProtected #'.$i] = ['StandardFormLogin', $config, [$get('/unprotected_resource')]];
            $scenarios['testRoutingErrorIsNotExposedForProtectedResourceWhenLoggedInWithInsufficientRights #'.$i] = ['StandardFormLogin', $config, [...$login, $get('/highly_protected_resource')]];
            $scenarios['testSecurityConfigurationForSingleIPAddress #'.$i] = ['StandardFormLogin', $config, [
                ['server', ['REMOTE_ADDR' => '10.10.10.10']],
                ['new_client', ['REMOTE_ADDR' => '10.10.20.10']],
                ['use_client', 0], $get('/secured-by-one-ip'),
                ['use_client', 1], $get('/secured-by-one-ip'),
            ]];
            $scenarios['testSecurityConfigurationForMultipleIPAddresses #'.$i] = ['StandardFormLogin', $config, [
                ['server', ['REMOTE_ADDR' => '1.1.1.1']],
                ['new_client', ['REMOTE_ADDR' => '2.2.2.2']],
                ['new_client', ['REMOTE_ADDR' => '203.0.113.0']],
                ['new_client', ['REMOTE_ADDR' => '192.168.1.1']],
                ['use_client', 0], $get('/secured-by-two-ips'),
                ['use_client', 1], $get('/secured-by-two-ips'),
                ['use_client', 0], $get('/secured-by-one-real-ip'),
                ['use_client', 0], $get('/secured-by-one-real-ipv6'),
                ['use_client', 2], $get('/secured-by-one-real-ip-with-mask'),
                ['use_client', 3], $get('/secured-by-two-ips'),
            ]];
            $scenarios['testSecurityConfigurationForExpression #'.$i] = ['StandardFormLogin', $config, [
                ['server', ['HTTP_USER_AGENT' => 'Firefox 1.0']],
                $get('/protected-via-expression'),
                ['new_client', []],
                $get('/protected-via-expression'),
                ['new_client', []],
                $get('/protected-via-expression'),
                ['follow_redirect'],
                ['submit', 'login', ['_username' => 'johannes', '_password' => 'test']],
                $get('/protected-via-expression'),
            ]];
        }
        $scenarios['testChannelRedirectDoesNotUseThePortOfAPreviousRequest'] = ['StandardFormLogin', 'base_config.yml', [
            ['disable_reboot'],
            $get('https://localhost:8443/en/'),
            $get('http://localhost/secured-by-https'),
        ]];
        $scenarios['testInvalidIpsInAccessControl'] = ['StandardFormLogin', 'invalid_ip_access_control.yml', []];
        $scenarios['testPublicHomepage'] = ['StandardFormLogin', 'base_config.yml', [$get('/en/'), ['cache_directive', 'public'], ['usage_index']]];

        return ['requires' => ['symfony/twig-bundle', 'symfony/expression-language'], 'scenarios' => $scenarios];
    })(),
    'AccessTokenTest' => (static function (): array {
        // Each request, then the response's WWW-Authenticate header.
        $get = static fn (string $path, array $server = []): array => [['request', 'GET', $path, [], $server], ['header', 'WWW-Authenticate']];
        $post = static fn (array $parameters, array $server = []): array => [['request', 'POST', '/foo', $parameters, $server], ['header', 'WWW-Authenticate']];
        $form = ['CONTENT_TYPE' => 'application/x-www-form-urlencoded'];
        $scenarios = [
            'testNoTokenHandlerConfiguredShouldFail' => ['AccessToken', 'config_no_handler.yml', []],
            'testNoTokenExtractorsConfiguredShouldFail' => ['AccessToken', 'config_no_extractors.yml', []],
            'testAnonymousAccessIsGranted' => ['AccessToken', 'config_anonymous.yml', $get('/bar')],
            'testDefaultFormEncodedBodySuccess' => ['AccessToken', 'config_body_default.yml', $post(['access_token' => 'VALID_ACCESS_TOKEN'], $form)],
            'testDefaultFormEncodedBodyFailure #0' => ['AccessToken', 'config_body_default.yml', $post(['access_token' => 'INVALID_ACCESS_TOKEN'], $form)],
            'testDefaultMissingFormEncodedBodyFail' => ['AccessToken', 'config_body_default.yml', $get('/foo')],
            'testCustomFormEncodedBodySuccess' => ['AccessToken', 'config_body_custom.yml', $post(['secured_token' => 'VALID_ACCESS_TOKEN'], $form)],
            'testCustomFormEncodedBodyFailure #0' => ['AccessToken', 'config_body_custom.yml', $post(['secured_token' => 'INVALID_ACCESS_TOKEN'], $form)],
            'testCustomMissingFormEncodedBodyShouldFail' => ['AccessToken', 'config_body_custom.yml', $post([])],
            'testDefaultHeaderAccessTokenSuccess' => ['AccessToken', 'config_header_default.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer VALID_ACCESS_TOKEN'])],
            'testMultipleAccessTokenExtractorSuccess' => ['AccessToken', 'config_multiple_extractors.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer VALID_ACCESS_TOKEN'])],
            'testDefaultHeaderAccessTokenFailure #0' => ['AccessToken', 'config_header_default.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN'])],
            'testDefaultMissingHeaderAccessTokenFail #0' => ['AccessToken', 'config_header_default.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'JWT INVALID_TOKEN_TYPE'])],
            'testDefaultMissingHeaderAccessTokenFail #1' => ['AccessToken', 'config_header_default.yml', $get('/foo', ['HTTP_X_FOO' => 'Missing-Header'])],
            'testDefaultMissingHeaderAccessTokenFail #2' => ['AccessToken', 'config_header_default.yml', $get('/foo', ['HTTP_X_AUTH_TOKEN' => 'this is not a token'])],
            'testCustomHeaderAccessTokenSuccess' => ['AccessToken', 'config_header_custom.yml', $get('/foo', ['HTTP_X_AUTH_TOKEN' => 'VALID_ACCESS_TOKEN'])],
            'testCustomHeaderAccessTokenFailure #0' => ['AccessToken', 'config_header_custom.yml', $get('/foo', ['HTTP_X_AUTH_TOKEN' => 'INVALID_ACCESS_TOKEN'])],
            'testCustomMissingHeaderAccessTokenShouldFail #0' => ['AccessToken', 'config_header_custom.yml', $get('/foo')],
            'testCustomMissingHeaderAccessTokenShouldFail #1' => ['AccessToken', 'config_header_custom.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer this is not a token'])],
            'testDefaultQueryAccessTokenSuccess' => ['AccessToken', 'config_query_default.yml', $get('/foo?access_token=VALID_ACCESS_TOKEN')],
            'testDefaultQueryAccessTokenFailure #0' => ['AccessToken', 'config_query_default.yml', $get('/foo?access_token=INVALID_ACCESS_TOKEN')],
            'testDefaultMissingQueryAccessTokenFail' => ['AccessToken', 'config_query_default.yml', $get('/foo')],
            'testCustomQueryAccessTokenSuccess' => ['AccessToken', 'config_query_custom.yml', $get('/foo?protection_token=VALID_ACCESS_TOKEN')],
            'testCustomQueryAccessTokenFailure #0' => ['AccessToken', 'config_query_custom.yml', $get('/foo?protection_token=INVALID_ACCESS_TOKEN')],
            'testCustomMissingQueryAccessTokenShouldFail' => ['AccessToken', 'config_query_custom.yml', $get('/foo')],
            'testSelfContainedTokens' => ['AccessToken', 'config_self_contained_token.yml', [['catch_exceptions', false], ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer SELF_CONTAINED_ACCESS_TOKEN'])]],
            'testCustomUserLoader' => ['AccessToken', 'config_custom_user_loader.yml', [['catch_exceptions', false], ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer SELF_CONTAINED_ACCESS_TOKEN'])]],
            'testProtectedResourceMetadataIsServedAndAdvertised' => ['AccessToken', 'config_resource_metadata.yml', [
                ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN']),
                ['header', 'Content-Type'],
                ...$get('/foo'),
                ['header', 'Content-Type'],
                ['request', 'GET', '/.well-known/oauth-protected-resource', [], []],
                ['header', 'Content-Type'],
            ]],
            'testTheProtectedResourceMetadataCanBeReadFromAnyOrigin' => ['AccessToken', 'config_resource_metadata.yml', [
                ['request', 'OPTIONS', '/.well-known/oauth-protected-resource', [], ['HTTP_ORIGIN' => 'https://client.example.org', 'HTTP_ACCESS_CONTROL_REQUEST_METHOD' => 'GET', 'HTTP_ACCESS_CONTROL_REQUEST_HEADERS' => 'mcp-protocol-version']],
                ['header', 'Access-Control-Allow-Origin'],
                ['header', 'Access-Control-Allow-Headers'],
                ['request', 'GET', '/.well-known/oauth-protected-resource', [], ['HTTP_ORIGIN' => 'https://client.example.org']],
                ['header', 'Access-Control-Allow-Origin'],
            ]],
            'testNoProtectedResourceMetadataRouteWithoutTheConfiguration' => ['AccessToken', 'config_header_default.yml', [static function ($client) {
                $client->request('GET', '/.well-known/oauth-protected-resource');

                return $client->getResponse()->getStatusCode();
            }]],
            'testTheEnvVarsOfTheResourceAreResolvedWhenTheContainerIsCompiled #0' => ['AccessToken', 'config_resource_metadata_env.yml', $resource = [
                ['disable_reboot'],
                ...$get('/foo'),
                ['request', 'GET', '/.well-known/oauth-protected-resource/foo', [], []],
            ], true, ['RESOURCE_URL' => 'http://localhost/foo']],
            'testTheEnvVarsOfTheResourceAreResolvedWhenTheContainerIsCompiled #1' => ['AccessToken', 'config_resource_metadata_env_host.yml', $resource, true, ['RESOURCE_HOST' => 'localhost']],
            'testAResourcePathIsResolvedAgainstTheOriginOfTheRequest #0' => ['AccessToken', 'config_resource_metadata_path.yml', [...$get('http://localhost/foo'), ['request', 'GET', 'http://localhost/.well-known/oauth-protected-resource/foo', [], []]], true],
            'testAResourcePathIsResolvedAgainstTheOriginOfTheRequest #1' => ['AccessToken', 'config_resource_metadata_path.yml', [...$get('https://api.example.com/foo'), ['request', 'GET', 'https://api.example.com/.well-known/oauth-protected-resource/foo', [], []]], true],
            'testAccessControlGrantedOnTheScopesTheTokenCarries' => ['AccessToken', 'config_scope.yml', $get('/foo', $scoped = ['HTTP_AUTHORIZATION' => 'Bearer SCOPED_ACCESS_TOKEN'])],
            'testTheInsufficientScopeChallengeAdvertisesTheResourceMetadata' => ['AccessToken', 'config_scope_metadata.yml', $get('/foo', $valid = ['HTTP_AUTHORIZATION' => 'Bearer VALID_ACCESS_TOKEN'])],
            'testAccessControlDeniedOnAMissingScope' => ['AccessToken', 'config_scope.yml', [...$get('/foo', $valid), ['header', 'Content-Type']]],
            'testTheApplicationWideAccessDeniedUrlStillApplies' => ['AccessToken', 'config_scope_denied_url.yml', $get('/foo', $valid)],
            'testTheApplicationWideAccessDeniedHandlerStillAnswersTheDenialsItUsedTo' => ['AccessToken', 'config_scope_app_handler.yml', [...$get('/bar', $valid), ...$get('/foo', $valid)]],
            'testAllowIfDeniedOnTheScopesItsChecksRequire' => ['AccessToken', 'config_scope_expression.yml', $get('/foo', $scoped)],
            'testIsGrantedDeniedOnAMissingScope' => ['AccessToken', 'config_scope.yml', $get('/scoped', $scoped)],
            'testIsGrantedDeniedOnOneOfTheScopesAnAttributeRequires' => ['AccessToken', 'config_scope.yml', $get('/all-scopes', $scoped)],
            'testADenialNoScopeTookPartInKeepsThePlainForbiddenResponse' => ['AccessToken', 'config_scope.yml', [static function ($client) use ($valid) {
                $client->request('GET', '/bar', [], [], $valid);

                return $client->getResponse()->getStatusCode();
            }, ['header', 'WWW-Authenticate']]],
            'testDpopBoundTokenIsAcceptedOnceWithItsProof' => ['AccessToken', 'config_dpop.yml', [static function ($client) {
                $server = Tokens::dpopServer('DPoP');
                $results = [];
                for ($i = 0; $i < 2; ++$i) {
                    $client->request('GET', '/foo', [], [], $server);
                    array_push($results, (string) $client->getResponse()->getStatusCode(), $client->getResponse()->getContent(), (string) $client->getResponse()->headers->get('WWW-Authenticate'));
                }

                return $results;
            }]],
            'testDpopFirewallDoesNotReadABearerToken' => ['AccessToken', 'config_dpop.yml', $bearer = [static function ($client) {
                $client->request('GET', '/foo', [], [], Tokens::dpopServer('Bearer'));

                return [(string) $client->getResponse()->getStatusCode(), (string) $client->getResponse()->headers->get('WWW-Authenticate')];
            }]],
            'testBearerFirewallRefusesADpopBoundToken' => ['AccessToken', 'config_oidc.yml', $bearer],
            'testOidcSuccess #0' => ['AccessToken', 'config_oidc.yml', [static function ($client) {
                $client->request('GET', '/foo', [], [], ['HTTP_AUTHORIZATION' => 'Bearer '.Tokens::jws(Tokens::claims())]);

                return [(string) $client->getResponse()->getStatusCode(), $client->getResponse()->getContent()];
            }]],
            'testOidcFailureWithJweEnforced' => ['AccessToken', 'config_oidc_jwe.yml', $jws = [static function ($client) {
                $client->request('GET', '/foo', [], [], ['HTTP_AUTHORIZATION' => 'Bearer '.Tokens::jws(Tokens::claims())]);

                return [(string) $client->getResponse()->getStatusCode(), (string) $client->getResponse()->headers->get('WWW-Authenticate')];
            }]],
            'testOidcDiscoveryFailureWithJweEnforced' => ['AccessToken', 'config_oidc_jwe_discovery.yml', $jws],
            'testOidcDiscoveryHandlerDecoratedWithoutResetSurvivesServicesReset #0' => ['AccessToken', 'config_oidc_discovery_decorated.yml', $decorated = [
                ['disable_reboot'],
                ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN']),
                ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN']),
            ]],
            'testOidcDiscoveryHandlerDecoratedWithoutResetSurvivesServicesReset #1' => ['AccessToken', 'config_oidc_user_info_discovery_decorated.yml', $decorated],
            'testOAuth2IntrospectionSuccess' => ['AccessToken', 'config_oauth2.yml', [...$get('/foo', $valid), $introspection = static function ($client) {
                $request = $client->getContainer()->get(Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\AccessTokenBundle\Security\Handler\IntrospectionResponseFactory::class)->requests[0];

                return [$request['method'], $request['url'], $request['options']['normalized_headers']['authorization'][0], $request['options']['normalized_headers']['accept'][0], $request['options']['body']];
            }]],
            'testOAuth2IntrospectionFailureOnAnInactiveToken' => ['AccessToken', 'config_oauth2.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN'])],
            'testOAuth2IntrospectionSuccessWithASignedResponse' => ['AccessToken', 'config_oauth2_signed.yml', [...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer SIGNED_ACCESS_TOKEN']), $introspection]],
            'testOAuth2IntrospectionFailureOnAnUnsignedResponse' => ['AccessToken', 'config_oauth2_signed.yml', $get('/foo', $valid)],
            'testOAuth2IntrospectionFailureOnAForeignIssuer' => ['AccessToken', 'config_oauth2.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer FOREIGN_ISSUER_ACCESS_TOKEN'])],
            'testOAuth2IntrospectionFailureOnAUserTheUserProviderDoesNotKnow' => ['AccessToken', 'config_oauth2.yml', $get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer UNKNOWN_USER_ACCESS_TOKEN'])],
            'testLoginUserOnAStatelessFirewallSurvivesKernelReboots' => ['AccessToken', 'config_login_user.yml', [['login_user', 'dunglas', null, ['ROLE_USER'], 'api'], ...$get('/foo'), ...$get('/foo')]],
            'testLoginUserOnAStatelessFirewallGivesTheTokenAttributes' => ['AccessToken', 'config_login_user.yml', [
                ['login_user', 'dunglas', null, ['ROLE_USER'], 'api', ['oauth2_scope' => ['profile:write']]],
                ...$get('/scoped'),
                ['login_user', 'dunglas', null, ['ROLE_USER'], 'api', ['oauth2_scope' => ['profile:read']]],
                ...$get('/scoped'),
            ]],
            'testLoginUserOnAStatelessFirewallLoadsTheUserFromItsUserProvider' => ['AccessToken', 'config_login_user.yml', [['login_user', 'unknown', null, ['ROLE_USER'], 'api'], ...$get('/foo')]],
            'testAnAccessTokenSentWithTheRequestPrevailsOverLoginUser' => ['AccessToken', 'config_login_user.yml', [['login_user', 'dunglas', null, ['ROLE_USER'], 'api'], ...$get('/foo', ['HTTP_AUTHORIZATION' => 'Bearer INVALID_ACCESS_TOKEN'])]],
            'testRestartLogsOutOfAStatelessFirewall' => ['AccessToken', 'config_login_user.yml', [['login_user', 'dunglas', null, ['ROLE_USER'], 'api'], ...$get('/foo'), ['restart'], ...$get('/foo')]],
            'testCasSuccess' => ['AccessToken', 'config_cas.yml', [['cas_mock'], ...$get('/foo?ticket=PGTIOU-84678-8a9d')]],
        ];

        return ['requires' => ['symfony/serializer', 'symfony/http-client', 'symfony/expression-language', 'symfony/console'], 'jose' => true, 'scenarios' => $scenarios];
    })(),
    'JsonLoginLdapTest' => [
        'requires' => ['symfony/ldap'],
        'scenarios' => [
            'testKernelBoot' => ['JsonLoginLdap', 'config.yml', []],
            'testDefaultJsonLdapLoginSuccess' => ['JsonLoginLdap', 'config.yml', [
                ['ldap_stub'],
                ['request', 'POST', '/login', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "spomky", "password": "foo"}}'],
            ], true],
            'testLdapUsersOnlyLeavesOtherProvidersToTheRegularPasswordChecker' => ['JsonLoginLdap', 'ldap_users_only.yml', $ldapUsersOnly('bob', 'db-pass'), true],
            'testLdapUsersOnlyStillRejectsAWrongPasswordFromAnotherProvider' => ['JsonLoginLdap', 'ldap_users_only.yml', $ldapUsersOnly('bob', 'nope'), true],
            'testLdapUsersOnlyStillBindsLdapUsers' => ['JsonLoginLdap', 'ldap_users_only.yml', $ldapUsersOnly('spomky', 'ldap-pass'), true],
            'testLdapUsersOnlyAppliesToItsOwnAuthenticator' => ['JsonLoginLdap', 'ldap_users_only_mixed.yml', [
                ['disable_reboot'],
                ...$ldapUsersOnly('bob', 'db-pass'),
                ['request', 'GET', '/login', [], ['PHP_AUTH_USER' => 'bob', 'PHP_AUTH_PW' => 'db-pass']],
                ['ldap_checked'],
            ], true],
        ],
    ],
    'ExpressionLanguageProviderTest' => [
        'requires' => ['symfony/expression-language'],
        'scenarios' => [
            'testTheSecurityFunctionsAreEvaluatedThroughTheServices' => ['ExpressionLanguageProvider', 'config.yml', [static function ($client) {
                $container = $client->getContainer();
                $user = new Symfony\Component\Security\Core\User\InMemoryUser('chalasr', 'the-password', ['ROLE_FOO']);
                $container->get('test.request_stack')->push(new Symfony\Component\HttpFoundation\Request());
                $container->get('test.security.token_storage')->setToken(new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken($user, 'main', ['ROLE_FOO']));
                $language = new Symfony\Component\ExpressionLanguage\ExpressionLanguage();
                $language->registerProvider($container->get('test.security.expression_language_provider'));

                return [$user === $language->evaluate('current_user()'), $language->evaluate('is_granted("ROLE_FOO")'), $language->evaluate('is_granted("ROLE_BAR")'), $language->evaluate('is_authenticated()')];
            }]],
            'testTheSecurityFunctionsAreAvailableInControllerExpressions' => ['ExpressionLanguageProvider', 'config.yml', [static function ($client) {
                $container = $client->getContainer();
                $user = new Symfony\Component\Security\Core\User\InMemoryUser('chalasr', 'the-password', ['ROLE_FOO']);
                $container->get('test.request_stack')->push($request = new Symfony\Component\HttpFoundation\Request());
                $container->get('test.security.token_storage')->setToken(new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken($user, 'main', ['ROLE_FOO']));
                $language = $container->get('test.controller.expression_language');
                $variables = ['request' => $request, 'args' => [], 'this' => null];

                return [$user === $language->evaluate('current_user()', $variables), 'chalasr' === $language->evaluate('current_user().getUserIdentifier()', $variables), $language->evaluate('is_granted("ROLE_FOO")', $variables)];
            }]],
            'testConstantFunctionAllowsAnyConstant' => ['ExpressionLanguageProvider', 'config.yml', [static fn ($client) => array_map(
                static fn (string $id): bool => \PHP_VERSION === $client->getContainer()->get('test.security.'.$id.'_attribute_expression_language')->evaluate('constant("PHP_VERSION")'),
                ['is_granted', 'is_csrf_token_valid'],
            )]],
        ],
    ],
    'IsGrantedTest' => (static function (): array {
        $post = static fn (string $path, string $content): Closure => static function ($client) use ($path, $content) {
            $client->request('POST', $path, [], [], ['CONTENT_TYPE' => 'application/json'], $content);

            return $client->getResponse()->getStatusCode();
        };
        $mapped = [
            ['request', 'POST', '/post', [], ['CONTENT_TYPE' => 'application/json'], '{"title": "allowed"}'],
            $post('/post', '{"title": "denied"}'),
        ];

        return ['requires' => ['symfony/serializer', 'symfony/property-access', 'symfony/property-info', 'symfony/expression-language'], 'scenarios' => [
            'testVoterReceivesThePayloadMappedFromTheRequest #0' => ['IsGranted', 'config.yml', $mapped],
            'testVoterReceivesThePayloadMappedFromTheRequest #1' => ['IsGranted', 'config_decorated.yml', $mapped],
            'testChecksWorkWithoutTheSerializer' => ['IsGranted', 'config_no_serializer.yml', [['request', 'GET', '/posts', [], []]]],
            'testChecksRunInTheOrderTheyAreDeclared' => ['IsGranted', 'config.yml', [
                $post('/post/closed', '{"title": '),
                $post('/post/closed-after-mapping', '{"title": '),
            ]],
        ]];
    })(),
    'OidcLoginRouteLoaderTest' => (static function (): array {
        $logged = static function (string $config, array $response, int $status = 200): array {
            return ['OidcLoginRouteLoader', $config, [
                ['login_user', 'john', 'test', ['ROLE_USER'], 'oidc', ['oauth2_access_token' => 'access-123', 'oauth2_refresh_token' => 'refresh-123', 'oauth2_access_token_expires_at' => time() - 1]],
                static function ($client) use ($response, $status) {
                    Tokens::provider($client, $response, $status);
                    $client->getContainer()->get('security.token_storage')->setToken(null);
                    $client->request('GET', '/oidc/start');
                    $token = $client->getRequest()->getSession()->get('_security_oidc');
                    if (null === $token) {
                        return null;
                    }
                    $token = unserialize($token);

                    return [$token->getAttribute('oauth2_access_token'), $token->getAttribute('oauth2_refresh_token'), $token->getAttribute('oauth2_access_token_expires_at') > time() ? 'renewed' : 'expired'];
                },
            ]];
        };
        $renewed = ['access_token' => 'access-456', 'refresh_token' => 'refresh-456', 'expires_in' => 300];
        $start = [static function ($client) {
            Tokens::provider($client);
            $client->request('GET', '/oidc/start');
            $location = parse_url($client->getResponse()->headers->get('Location'));
            parse_str($location['query'], $query);
            foreach (['state', 'nonce', 'code_challenge'] as $random) {
                $query[$random] = '' === ($query[$random] ?? '') ? 'EMPTY' : 'RANDOM';
            }

            return [(string) $client->getResponse()->getStatusCode(), $location['scheme'].'://'.$location['host'].$location['path'], ...array_map(static fn ($k, $v) => $k.'='.$v, array_keys($query), $query)];
        }];
        $routes = static function ($client) {
            $lines = [];
            foreach ($client->getContainer()->get('test.service_container')->get('router')->getRouteCollection()->all() as $name => $route) {
                $lines[] = $name.' '.$route->getPath().' '.json_encode($route->getDefaults(), \JSON_UNESCAPED_SLASHES);
            }

            return $lines;
        };

        return ['requires' => ['symfony/http-client', 'symfony/console'], 'jose' => true, 'scenarios' => [
            'testRouteLoaderCanBeImportedWithoutOidcLoginFirewall' => ['OidcLoginRouteLoader', 'config.yml', [$routes]],
            'testLogoutRouteLoaderServiceIsDeprecated' => ['OidcLoginRouteLoader', 'config_legacy_logout_route_loader.yml', [static function ($client) use ($routes) {
                $messages = [];
                set_error_handler(static function ($type, $message) use (&$messages) {
                    $messages[] = $message;

                    return true;
                });
                try {
                    return [...$routes($client), ...$messages];
                } finally {
                    restore_error_handler();
                }
            }]],
            'testRouteLoaderDeclaresTheCallbackAndStartRoutes' => ['OidcLoginRouteLoader', 'config_oidc.yml', [$routes]],
            'testStartRouteRedirectsToTheProvider' => ['OidcLoginRouteLoader', 'config_oidc.yml', $start],
            'testTheAuthorizationRequestEventCanTailorTheParams' => ['OidcLoginRouteLoader', 'config_oidc_event.yml', $start],
            'testTheAccessTokenIsRenewedOnTheNextRequest' => $logged('config_oidc_refresh.yml', $renewed),
            'testTheAccessTokenIsRenewedOnALazyFirewall' => $logged('config_oidc_refresh_lazy.yml', $renewed),
            'testTheUserIsLoggedOutWhenTheProviderRejectsTheRefreshToken' => $logged('config_oidc_refresh.yml', ['error' => 'invalid_grant'], 400),
            'testTheUserIsLoggedOutOnALazyFirewallWhenTheProviderRejectsTheRefreshToken' => $logged('config_oidc_refresh_lazy.yml', ['error' => 'invalid_grant'], 400),
            'testTheAccessTokenIsNotRenewedWithoutTheOption' => $logged('config_oidc.yml', ['access_token' => 'access-456']),
            'testTheStartRouteNamesTheDpopKey' => ['OidcLoginRouteLoader', 'config_oidc_dpop.yml', $start],
            'testTheAccessTokenIsRenewedWithADpopProof' => $logged('config_oidc_dpop.yml', ['access_token' => 'access-456', 'token_type' => 'DPoP', 'expires_in' => 300]),
            'testARenewedAccessTokenTheProviderDidNotBindIsRefused' => $logged('config_oidc_dpop.yml', ['access_token' => 'access-456', 'token_type' => 'Bearer', 'expires_in' => 300]),
        ]];
    })(),
    'OidcBackChannelLogoutTest' => (static function (): array {
        $ended = static fn (string $config, string $context, ?string $sid, string $path): array => ['OidcLoginRouteLoader', $config, [
            ['disable_reboot'],
            static function ($client) use ($context, $sid, $path) {
                $user = new Symfony\Component\Security\Core\User\InMemoryUser('john', 'test', ['ROLE_USER']);
                if (null === $sid) {
                    $client->loginUser($user, $context);
                } else {
                    $token = new Symfony\Component\Security\Http\Authenticator\Token\PostAuthenticationToken($user, 'oidc', $user->getRoles());
                    $token->setAttribute('oidc_sid', $sid);
                    $session = $client->getSession();
                    $session->set('_security_'.$context, serialize($token));
                    $session->save();
                }
                Tokens::provider($client);
                if (null === $sid) {
                    $client->getContainer()->get('security.token_storage')->setToken(null);
                }
                $cookie = $client->getCookieJar()->get('MOCKSESSID');
                $client->getCookieJar()->clear();
                $client->request('POST', '/oidc/backchannel-logout', ['logout_token' => Tokens::logoutToken('session-42')]);
                $status = $client->getResponse()->getStatusCode();
                $noStore = str_contains($client->getResponse()->headers->get('Cache-Control'), 'no-store');
                $client->getCookieJar()->set($cookie);
                $client->request('GET', $path);
                $session = $client->getRequest()->getSession();

                return [200 === $status, $noStore, null === $session->get('_security_'.$context), $cookie->getValue() === $session->getId()];
            },
        ]];

        return ['requires' => ['symfony/http-client', 'symfony/console'], 'jose' => true, 'scenarios' => [
            'testTheLoginOfAnEndedProviderSessionIsDeauthenticatedOnTheNextRequest own context' => $ended('config_oidc_backchannel.yml', 'oidc', 'session-42', '/oidc/start'),
            'testTheLoginOfAnEndedProviderSessionIsDeauthenticatedOnTheNextRequest context shared with a firewall declared first' => $ended('config_oidc_backchannel_shared_context.yml', 'shared', 'session-42', '/oidc/start'),
            'testTheLoginIsAlsoRefusedOnAnotherFirewallOfTheContext' => $ended('config_oidc_backchannel_shared_context.yml', 'shared', 'session-42', '/admin/protected'),
            'testTheLoginOfAnotherProviderSessionIsKept' => $ended('config_oidc_backchannel.yml', 'oidc', 'session-43', '/oidc/start'),
            'testALoginOfAnotherAuthenticatorOfTheContextIsLeftAlone' => $ended('config_oidc_backchannel_shared_context.yml', 'shared', null, '/admin/protected'),
        ]];
    })(),
    'AuthenticatorTest' => [
        'scenarios' => [
            'testFirewallUserProvider #0' => ['Authenticator', 'firewall_user_provider.yml', [['request', 'GET', '/profile', [], ['HTTP_X-USER-EMAIL' => 'jane@example.org']]]],
            'testFirewallUserProvider #1' => ['Authenticator', 'firewall_user_provider.yml', [['request', 'GET', '/profile', [], ['HTTP_X-USER-EMAIL' => 'john@example.org']]]],
            'testWithoutUserProvider #0' => ['Authenticator', 'no_user_provider.yml', [['request', 'GET', '/profile', [], ['HTTP_X-USER-EMAIL' => 'jane@example.org']]]],
            'testWithoutUserProvider #1' => ['Authenticator', 'no_user_provider.yml', [['request', 'GET', '/profile', [], ['HTTP_X-USER-EMAIL' => 'john@example.org']]]],
            'testLoginUsersWithMultipleFirewalls #0' => ['Authenticator', 'multiple_firewall_user_provider.yml', [
                ['request', 'GET', '/main/login/check', [], []],
                ['request', 'POST', '/main/login/check', ['_username' => 'jane@example.org', '_password' => 'test'], []],
                ['request', 'GET', '/main/user_profile', [], []],
            ]],
            'testLoginUsersWithMultipleFirewalls #1' => ['Authenticator', 'multiple_firewall_user_provider.yml', [
                ['request', 'GET', '/main/login/check', [], []],
                ['request', 'POST', '/custom/login/check', ['_username' => 'john@example.org', '_password' => 'test'], []],
                ['request', 'GET', '/custom/user_profile', [], []],
            ]],
            'testMultipleFirewalls' => ['Authenticator', 'multiple_firewalls.yml', [
                ['request', 'POST', '/firewall1/login', ['_username' => 'jane@example.org', '_password' => 'test'], []],
                ['request', 'GET', '/firewall2/profile', [], []],
            ]],
            'testCustomSuccessHandler' => ['Authenticator', 'custom_handlers.yml', [
                ['request', 'POST', '/firewall1/login', ['_username' => 'jane@example.org', '_password' => 'test'], []],
                ['request', 'POST', '/firewall1/dummy_login', ['_username' => 'jane@example.org', '_password' => 'test'], []],
            ]],
            'testCustomFailureHandler' => ['Authenticator', 'custom_handlers.yml', [
                ['request', 'POST', '/firewall1/login', ['_username' => 'jane@example.org', '_password' => 'wrong'], []],
                ['request', 'POST', '/firewall1/dummy_login', ['_username' => 'jane@example.org', '_password' => 'wrong'], []],
            ]],
        ],
    ],
];
$testClass = $argv[1] ?? '';
if (!isset($cases[$testClass])) {
    fwrite(STDERR, 'usage: security_bundle_functional_kernel.php <'.implode('|', array_keys($cases)).">\n");
    exit(1);
}
$case = $cases[$testClass];

$versions = upstream_install('symfony/security-bundle', ['symfony/framework-bundle', 'symfony/form', 'symfony/validator', 'symfony/security-csrf', 'symfony/asset', 'symfony/browser-kit', 'symfony/yaml', ...($case['requires'] ?? [])]);
if ($case['jose'] ?? false) {
    if (!is_file('/jose/vendor/autoload.php')) {
        fwrite(STDERR, "web-token/jwt-library is not mounted at /jose (JOSE_VENDOR_DIR)\n");
        exit(1);
    }
    // symfony/cache's wrapper of a value with metadata: its class name is no
    // word, so upstream_install()'s class map does not have it.
    require_once '/work/upstream/symfony/cache/Traits/ValueWrapper.php';
    // Only the packages upstream/ does not have.
    $jose = require '/jose/vendor/autoload.php';
    $jose->unregister();
    spl_autoload_register(static fn (string $class) => preg_match('/^(Jose|SpomkyLabs|Brick)\\\\/', $class) ? $jose->loadClass($class) : null);
}

$app = '/tmp/app';
$fs = new Filesystem();
$fs->copy(FUNCTIONAL.'/app/AppKernel.php', $app.'/AppKernel.php');
$fs->mirror(FUNCTIONAL.'/app/config', $app.'/config');
$fs->mirror(FUNCTIONAL.'/app/templates', $app.'/templates');
$testCases = array_unique(isset($case['scenarios']) ? array_column($case['scenarios'], 0) : [$case['test_case']]);
foreach ($testCases as $testCase) {
    $fs->mirror(FUNCTIONAL.'/app/'.$testCase, $app.'/'.$testCase);
}
require $app.'/AppKernel.php';
if ('IsGrantedTest' === $testClass) {
    $source = file_get_contents(FUNCTIONAL.'/IsGrantedTest.php');
    $header = substr($source, strpos($source, 'namespace '), strpos($source, 'class IsGrantedTest') - strpos($source, 'namespace '));
    eval($header.substr($source, strpos($source, "class IsGrantedPost\n")));
}
if ('SecurityTest' === $testClass) {
    $source = file_get_contents(FUNCTIONAL.'/SecurityTest.php');
    $header = substr($source, strpos($source, 'namespace '), strpos($source, 'class SecurityTest') - strpos($source, 'namespace '));
    eval($header.substr($source, strpos($source, 'final class UserWithoutEquatable')));
}

// AbstractWebTestCase::getVarDir() and the default environment.
$varDir = 'SB'.$testClass;
$environment = static fn (string $testCase): string => strtolower($varDir.$testCase);
$tmp = sys_get_temp_dir().'/'.$varDir;
$root = static fn (string $s): string => str_replace([$app, '/work/upstream'], ['ROOT/project', 'ROOT/vendor'], preg_replace('#'.preg_quote($tmp, '#').'(-\d+)?#', 'ROOT/var', $s));

// The chain of a throwable: [class, message] pairs, outermost first.
$chain = static function (Throwable $e) use ($root): array {
    $chain = [];
    for (; $e; $e = $e->getPrevious()) {
        $chain[] = [get_class($e), $root($e->getMessage())];
    }

    return $chain;
};

// A response as a step's result.
$responseOf = static fn ($response): array => [
    $response->getStatusCode(),
    $response->getContent(),
    $response->headers->get('location'),
    array_map(static fn ($c) => [$c->getName(), $c->getValue(), $c->getPath(), $c->getDomain(), $c->isSecure(), $c->isHttpOnly(), $c->getSameSite()], $response->headers->getCookies()),
];

// JsonLoginLdapTest::mockLdapAdapter()'s adapter.
function ldap_mock(ArrayObject $checked): Symfony\Component\Ldap\Adapter\AdapterInterface
{
    $connection = new class($checked) implements Symfony\Component\Ldap\Adapter\ConnectionInterface {
        public function __construct(private ArrayObject $checked) {}
        public function isBound(): bool { return true; }
        public function bind(?string $dn = null, #[\SensitiveParameter] ?string $password = null): void
        {
            if (!preg_match('/^uid=([^,]++),/', (string) $dn, $m)) {
                return;
            }
            $this->checked[] = $m[1];
            if ('spomky' !== $m[1] || 'ldap-pass' !== $password) {
                throw new Symfony\Component\Ldap\Exception\InvalidCredentialsException();
            }
        }
        public function saslBind(?string $dn = null, #[\SensitiveParameter] ?string $password = null, ?string $mech = null, ?string $realm = null, ?string $authcId = null, ?string $authzId = null, ?string $props = null): void {}
        public function whoami(): string { return ''; }
    };

    return new class($connection) implements Symfony\Component\Ldap\Adapter\AdapterInterface {
        public function __construct(private Symfony\Component\Ldap\Adapter\ConnectionInterface $connection) {}
        public function getConnection(): Symfony\Component\Ldap\Adapter\ConnectionInterface { return $this->connection; }
        public function createQuery(string $dn, string $query, array $options = []): Symfony\Component\Ldap\Adapter\QueryInterface
        {
            $entries = str_contains($query, 'spomky') ? [new Symfony\Component\Ldap\Entry('uid=spomky,dc=onfroy,dc=net', ['uid' => ['spomky']])] : [];

            return new class($entries) implements Symfony\Component\Ldap\Adapter\QueryInterface {
                public function __construct(private array $entries) {}
                public function execute(): Symfony\Component\Ldap\Adapter\CollectionInterface
                {
                    return new class($this->entries) extends ArrayObject implements Symfony\Component\Ldap\Adapter\CollectionInterface {
                        public function toArray(): array { return $this->getArrayCopy(); }
                    };
                }
            };
        }
        public function getEntryManager(): Symfony\Component\Ldap\Adapter\EntryManagerInterface { throw new LogicException('not stubbed'); }
        public function escape(string $subject, string $ignore = '', int $flags = 0): string { return $subject; }
    };
}

$kernels = [];
$scenarios = [];
$varDirs = 0;
foreach ($case['scenarios'] ?? [] as $name => $scenario) {
    // A var directory of its own: no routes, sessions or used login links of
    // another scenario.
    $scenarioTmp = $tmp.'-'.++$varDirs;
    [$testCase, $rootConfig, $steps] = $scenario;
    $debug = $scenario[3] ?? false;
    $_SERVER['APP_RUNTIME_MODE'] = 'web=1';
    $kernel = new AppKernel($scenarioTmp, $testCase, $rootConfig, $environment($testCase), $debug);
    $loginLink = null;
    $savedCookie = null;
    if (class_exists(Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\RememberMeBundle\Security\UserChangingUserProvider::class, false)) {
        Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\RememberMeBundle\Security\UserChangingUserProvider::$changePassword = false;
    }
    $_ENV = $env = ($scenario[4] ?? []) + $_ENV;
    try {
        $kernel->boot();
    } catch (Throwable $e) {
        // A kernel that does not boot: the error chain is the scenario's
        // only result.
        $scenarios[$name] = [$chain($e)];
        continue;
    } finally {
        $_ENV = array_diff_key($env, $scenario[4] ?? []);
    }
    $client = $kernel->getContainer()->get('test.client');
    $clients = [$client];
    $results = [];
    foreach ($steps as $step) {
        if ($step instanceof Closure) {
            try {
                $results[] = $step($client);
            } catch (Throwable $e) {
                fwrite(STDERR, $name.': '.$e->getMessage()."\n");
                $results[] = $chain($e);
            }
            continue;
        }
        switch ($step[0]) {
            case 'mock_time':
                // ClockSensitiveTrait::mockTime().
                Symfony\Component\Clock\Clock::set(new Symfony\Component\Clock\MockClock(Symfony\Component\Clock\now($step[1])));
                $results[] = null;
                break;
            case 'restart':
                $client->restart();
                $results[] = null;
                break;
            case 'session_get':
                $results[] = $client->getRequest()->getSession()->get($step[1]);
                break;
            case 'form_value':
                $results[] = $client->getCrawler()->selectButton($step[1])->form()[$step[2]]->getValue();
                break;
            case 'token_class':
                $results[] = $client->getContainer()->get('test.service_container')->get('security.token_storage')->getToken()::class;
                break;
            case 'csrf_controller':
                $results[] = $client->getCrawler()->filter('input[name="_csrf_token"]')->attr('data-controller');
                break;
            case 'ldap_mock':
                $ldapChecked = new ArrayObject();
                $client->getContainer()->set('Symfony\Component\Ldap\Adapter\ExtLdap\Adapter', ldap_mock($ldapChecked));
                $results[] = null;
                break;
            case 'ldap_checked':
                $results[] = implode(',', $ldapChecked->getArrayCopy());
                break;
            case 'disable_reboot':
                $client->disableReboot();
                $results[] = null;
                break;
            case 'cookie':
                $client->getCookieJar()->set(new Symfony\Component\BrowserKit\Cookie($step[1], $step[2], (string) (time() + $step[3]), $step[4], $step[5]));
                $results[] = null;
                break;
            case 'login_link':
                // A request under the firewall on the request stack, then
                // the login link handler's createLoginLink() for a user:
                // whether the URL has the user, hash and expires parts.
                $client->getContainer()->get('test.service_container')->get(Symfony\Component\HttpFoundation\RequestStack::class)->push(Symfony\Component\HttpFoundation\Request::create($step[1]));
                $handler = $client->getContainer()->get('test.service_container')->get(Symfony\Component\Security\Http\LoginLink\LoginLinkHandlerInterface::class);
                $loginLink = $handler->createLoginLink(new Symfony\Component\Security\Core\User\InMemoryUser($step[2], $step[3]));
                $results[] = array_map(static fn ($part) => str_contains($loginLink->getUrl(), $part), ['user='.$step[2], 'hash=', 'expires=']);
                break;
            case 'create_login_link':
                // LoginLinkAuthenticationTest::createLoginLink().
                $requestStack = $client->getContainer()->get('test.service_container')->get(Symfony\Component\HttpFoundation\RequestStack::class);
                $requestStack->push(Symfony\Component\HttpFoundation\Request::create($step[1]));
                $loginLink = $client->getContainer()->get('test.service_container')->get(Symfony\Component\Security\Http\LoginLink\LoginLinkHandlerInterface::class)->createLoginLink(new Symfony\Component\Security\Core\User\InMemoryUser($step[2], $step[3]));
                $requestStack->pop();
                $results[] = null;
                break;
            case 'request_link_at':
                // The query of the link at another path.
                parse_str(parse_url($loginLink->getUrl(), \PHP_URL_QUERY), $query);
                $client->request('GET', $step[1].'?'.http_build_query($query));
                $results[] = $responseOf($client->getResponse());
                break;
            case 'link_as_cookie':
                parse_str(parse_url($loginLink->getUrl(), \PHP_URL_QUERY), $query);
                $client->getCookieJar()->set(new Symfony\Component\BrowserKit\Cookie($step[1], ':'.base64_encode($query['user']).':'.$query['expires'].':'.$query['hash']));
                $results[] = null;
                break;
            case 'cookie_as_link':
                [, $user, $expires, $hash] = explode(':', $client->getCookieJar()->get($step[1])->getValue(), 4);
                $client->getCookieJar()->clear();
                $client->request('GET', $step[2].'?'.http_build_query(['user' => base64_decode($user), 'expires' => $expires, 'hash' => $hash]));
                $results[] = $responseOf($client->getResponse());
                break;
            case 'same_cookie':
                $results[] = $savedCookie?->getValue() === $client->getCookieJar()->get($step[1])?->getValue();
                break;
            case 'profile_authenticated':
                $results[] = $client->getProfile()->getCollector('security')->isAuthenticated();
                break;
            case 'access_decisions':
                $results[] = count($client->getProfile()->getCollector('security')->getAccessDecisionLog());
                break;
            case 'session_cookie':
                // A saved session with an attribute, whose cookie the jar gets.
                $session = $client->getContainer()->get('test.service_container')->get('session.factory')->createSession();
                $session->set($step[1], $step[2]);
                $session->save();
                $savedCookie = new Symfony\Component\BrowserKit\Cookie($session->getName(), $session->getId(), null, null, 'localhost');
                $client->getCookieJar()->set($savedCookie);
                $results[] = null;
                break;
            case 'replaced_token_storage':
                // testTokenStorageCanBeReplacedByOneWithoutUsageTracking()'s
                // steps: whether the untracked storage is empty after the reset.
                $container = $client->getContainer()->get('test.service_container');
                $container->get('security.untracked_token_storage')->setToken(new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken(new Symfony\Component\Security\Core\User\InMemoryUser('foo', 'pass'), 'provider'));
                $container->set('security.token_storage', new Symfony\Component\Security\Core\Authentication\Token\Storage\TokenStorage());
                $container->get('services_resetter')->reset();
                $results[] = null === $container->get('security.untracked_token_storage')->getToken();
                break;
            case 'expression_decisions':
                // The decisions of testExpressionsDecideForTheTokenPassedToTheAccessDecisionManager();
                // 'expression_checks' gives what the decorated checker was asked.
                $container = $client->getContainer();
                $tokenStorage = $container->get('functional.test.security.token_storage');
                $manager = $container->get('functional.test.security.access_decision_manager');
                $checker = new class(new Symfony\Component\Security\Core\Authorization\AuthorizationChecker($tokenStorage, $manager)) implements Symfony\Component\Security\Core\Authorization\AuthorizationCheckerInterface {
                    public array $checks = [];
                    public function __construct(private Symfony\Component\Security\Core\Authorization\AuthorizationCheckerInterface $inner) {}
                    public function isGranted(mixed $attribute, mixed $subject = null, ?Symfony\Component\Security\Core\Authorization\AccessDecision $accessDecision = null): bool
                    {
                        $this->checks[] = $attribute;

                        return $this->inner->isGranted(...func_get_args());
                    }
                };
                $container->get('test.service_container')->set('security.authorization_checker', $checker);
                $tokenOf = static fn (string $name, string $role) => new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken(new Symfony\Component\Security\Core\User\InMemoryUser($name, null, [$role]), 'main', [$role]);
                $tokenStorage->setToken($admin = $tokenOf('admin', 'ROLE_ADMIN'));
                $expression = new Symfony\Component\ExpressionLanguage\Expression('is_granted("ROLE_ADMIN")');
                $results[] = [$manager->decide($admin, [$expression]), $manager->decide($tokenOf('user', 'ROLE_USER'), [$expression])];
                break;
            case 'expression_checks':
                $results[] = $checker->checks;
                break;
            case 'failing_request':
                // A request that a kernel.request listener fails, as does its error page.
                $dispatcher = $client->getContainer()->get('test.service_container')->get(Symfony\Component\EventDispatcher\EventDispatcherInterface::class);
                $fail = static fn () => throw new RuntimeException('Failing request.');
                $dispatcher->addListener('kernel.request', $fail);
                try {
                    $client->request('GET', $step[1]);
                    $results[] = $responseOf($client->getResponse());
                } catch (Throwable $e) {
                    $results[] = $chain($e);
                } finally {
                    $dispatcher->removeListener('kernel.request', $fail);
                }
                break;
            case 'deny_main_requests':
                $dispatcher->addListener('kernel.request', static fn ($event) => $event->isMainRequest() ? throw new Symfony\Component\Security\Core\Exception\AccessDeniedException() : null);
                $results[] = null;
                break;
            case 'request_link':
                $client->request('GET', $loginLink->getUrl());
                $response = $client->getResponse();
                $results[] = [
                    $response->getStatusCode(),
                    $response->getContent(),
                    $response->headers->get('location'),
                    array_map(static fn ($c) => [$c->getName(), $c->getValue(), $c->getPath(), $c->getDomain(), $c->isSecure(), $c->isHttpOnly(), $c->getSameSite()], $response->headers->getCookies()),
                ];
                break;
            case 'submit':
                // The form of the current page's button $step[1], with the
                // field values $step[2], submitted.
                try {
                    $form = $client->getCrawler()->selectButton($step[1])->form();
                    foreach ($step[2] as $field => $value) {
                        $form[$field] = $value;
                    }
                    $client->submit($form);
                    $results[] = $responseOf($client->getResponse());
                } catch (Throwable $e) {
                    $results[] = $chain($e);
                }
                break;
            case 'follow_redirect':
                try {
                    $client->followRedirect();
                    $results[] = $responseOf($client->getResponse());
                } catch (Throwable $e) {
                    $results[] = $chain($e);
                }
                break;
            case 'text':
                $results[] = $client->getCrawler()->text(null, true);
                break;
            case 'click':
                // The link $step[2] of the current page's links named $step[1], clicked.
                try {
                    $client->click($client->getCrawler()->selectLink($step[1])->links()[$step[2]]);
                    $results[] = $responseOf($client->getResponse());
                } catch (Throwable $e) {
                    $results[] = $chain($e);
                }
                break;
            case 'follow_redirects':
                $client->followRedirects($step[1] ?? true);
                $results[] = null;
                break;
            case 'profile_user':
                $results[] = $client->getProfile()->getCollector('security')->getUser();
                break;
            case 'links':
                $results[] = array_map(static fn ($link) => $link->getUri(), $client->getCrawler()->selectLink($step[1])->links());
                break;
            case 'server':
                $client->setServerParameters($step[1]);
                $results[] = null;
                break;
            case 'new_client':
                // ensureKernelShutdown(), then createClient($options,
                // $server): the clients made before keep their kernel.
                $kernel->getContainer()->get('test.service_container')->resetState();
                $kernel->shutdown();
                $kernel = new AppKernel($scenarioTmp, $testCase, $rootConfig, $environment($testCase), $debug);
                $kernel->boot();
                $clients[] = $client = $kernel->getContainer()->get('test.client');
                $client->setServerParameters($step[1]);
                $results[] = null;
                break;
            case 'use_client':
                $client = $clients[$step[1]];
                $results[] = null;
                break;
            case 'cache_directive':
                $results[] = $client->getResponse()->headers->getCacheControlDirective($step[1]);
                break;
            case 'usage_index':
                $results[] = $kernel->getContainer()->get('test.service_container')->get('request_tracker_subscriber')->getLastRequest()->getSession()->getUsageIndex();
                break;
            case 'header':
                $results[] = $client->getResponse()->headers->get($step[1]);
                break;
            case 'catch_exceptions':
                $client->catchExceptions($step[1]);
                $results[] = null;
                break;
            case 'ldap_stub':
                // JsonLoginLdapTest::testDefaultJsonLdapLoginSuccess()'s
                // stubs: what createStub() gives for a method with no
                // configured value (false, '', a stub of the return type).
                $connection = new class implements Symfony\Component\Ldap\Adapter\ConnectionInterface {
                    public function isBound(): bool { return false; }
                    public function bind(?string $dn = null, #[\SensitiveParameter] ?string $password = null): void {}
                    public function saslBind(?string $dn = null, #[\SensitiveParameter] ?string $password = null, ?string $mech = null, ?string $realm = null, ?string $authcId = null, ?string $authzId = null, ?string $props = null): void {}
                    public function whoami(): string { return ''; }
                };
                $collection = new class([new Symfony\Component\Ldap\Entry('', ['uid' => ['spomky']])]) extends ArrayObject implements Symfony\Component\Ldap\Adapter\CollectionInterface {
                    public function toArray(): array { return $this->getArrayCopy(); }
                };
                $query = new class($collection) implements Symfony\Component\Ldap\Adapter\QueryInterface {
                    public function __construct(private Symfony\Component\Ldap\Adapter\CollectionInterface $collection) {}
                    public function execute(): Symfony\Component\Ldap\Adapter\CollectionInterface { return $this->collection; }
                };
                $client->getContainer()->set('Symfony\Component\Ldap\Adapter\ExtLdap\Adapter', new class($connection, $query) implements Symfony\Component\Ldap\Adapter\AdapterInterface {
                    public function __construct(private Symfony\Component\Ldap\Adapter\ConnectionInterface $connection, private Symfony\Component\Ldap\Adapter\QueryInterface $query) {}
                    public function getConnection(): Symfony\Component\Ldap\Adapter\ConnectionInterface { return $this->connection; }
                    public function createQuery(string $dn, string $query, array $options = []): Symfony\Component\Ldap\Adapter\QueryInterface { return $this->query; }
                    public function getEntryManager(): Symfony\Component\Ldap\Adapter\EntryManagerInterface { throw new LogicException('not stubbed'); }
                    public function escape(string $subject, string $ignore = '', int $flags = 0): string { return ''; }
                });
                $results[] = null;
                break;
            case 'cas_mock':
                // AccessTokenTest::testCasSuccess()'s CAS server response.
                $client->getContainer()->set('Symfony\Contracts\HttpClient\HttpClientInterface', new Symfony\Component\HttpClient\MockHttpClient(new Symfony\Component\HttpClient\Response\MockResponse(<<<BODY
                        <cas:serviceResponse xmlns:cas='http://www.yale.edu/tp/cas'>
                            <cas:authenticationSuccess>
                                <cas:user>dunglas</cas:user>
                                <cas:proxyGrantingTicket>PGTIOU-84678-8a9d</cas:proxyGrantingTicket>
                            </cas:authenticationSuccess>
                        </cas:serviceResponse>
                    BODY
                )));
                $results[] = null;
                break;
            case 'jar_get':
                $results[] = null !== $client->getCookieJar()->get($step[1]);
                break;
            case 'login_user':
                $client->loginUser(new Symfony\Component\Security\Core\User\InMemoryUser($step[1], $step[2], $step[3]), $step[4], $step[5] ?? []);
                $results[] = null;
                break;
            case 'set_property':
                $client->getContainer()->get('test.service_container')->get($step[1])->{$step[2]} = $step[3];
                $results[] = null;
                break;
            case 'helper_user':
                $results[] = $client->getContainer()->get('test.service_container')->get('security.helper')->getUser()?->getUserIdentifier();
                break;
            case 'array_user':
                $class = 'InMemoryUser' === $step[2] ? Symfony\Component\Security\Core\User\InMemoryUser::class : Symfony\Bundle\SecurityBundle\Tests\Functional\UserWithoutEquatable::class;
                $provider = $client->getContainer()->get('security.user.provider.array');
                if ('add' === $step[1]) {
                    $provider->addUser(new $class($step[3], $step[4], $step[5]));
                } else {
                    $provider->setUser($step[3], new $class($step[3], $step[4], $step[5]));
                }
                $results[] = null;
                break;
            case 'helper_checks':
                $container = $client->getContainer();
                if ('service' === $step[1]) {
                    $token = new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken(new Symfony\Component\Security\Core\User\InMemoryUser('foo', 'pass'), 'provider', ['ROLE_USER']);
                    $container->get('functional.test.security.token_storage')->setToken($token);
                    $security = $container->get('functional_test.security.helper');
                    $request = new Symfony\Component\HttpFoundation\Request();
                    $request->server->set('REQUEST_URI', '/main/foo');
                    $config = $security->getFirewallConfig($request);
                    $results[] = [$security->isGranted('ROLE_USER'), $token === $security->getToken(), $config instanceof Symfony\Bundle\SecurityBundle\Security\FirewallConfig, 'main' === $config?->getName()];
                } else {
                    $loggedInUser = new Symfony\Component\Security\Core\User\InMemoryUser('foo', 'pass', ['ROLE_USER', 'ROLE_FOO']);
                    $offlineUser = new Symfony\Component\Security\Core\User\InMemoryUser('bar', 'pass', ['ROLE_USER', 'ROLE_BAR']);
                    $container->get('functional.test.security.token_storage')->setToken(new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken($loggedInUser, 'provider', $loggedInUser->getRoles()));
                    $security = $container->get('functional_test.security.helper');
                    $results[] = [$security->isGranted('ROLE_FOO'), $security->isGranted('ROLE_BAR'), $security->isGrantedForUser($offlineUser, 'ROLE_BAR'), $security->isGrantedForUser($offlineUser, 'ROLE_FOO')];
                }
                break;
            case 'jar_cookie':
                $c = $client->getCookieJar()->get($step[1]);
                $results[] = null === $c ? null : [$c->getPath(), $c->getDomain(), $c->isSecure(), $c->isHttpOnly(), $c->getSameSite()];
                break;
            case 'expire':
                $client->getCookieJar()->expire($step[1]);
                $results[] = null;
                break;
            case 'save_cookie':
                $savedCookie = $client->getCookieJar()->get($step[1]);
                $results[] = null !== $savedCookie;
                break;
            case 'restore_cookie':
                $client->getCookieJar()->set($savedCookie);
                $results[] = null;
                break;
            case 'change_password':
                Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\RememberMeBundle\Security\UserChangingUserProvider::$changePassword = true;
                $results[] = null;
                break;
            case 'csrf_set':
            case 'csrf_has':
                $result = null;
                $dispatcher = $client->getContainer()->get(Symfony\Component\EventDispatcher\EventDispatcherInterface::class);
                $listener = static function ($event) use ($client, $step, &$result) {
                    $storage = $client->getContainer()->get('security.csrf.token_storage');
                    if ('csrf_set' === $step[0]) {
                        $storage->setToken($step[1], $step[2]);
                    } else {
                        $result = $storage->hasToken($step[1]);
                    }
                    $event->setResponse(new Symfony\Component\HttpFoundation\Response(''));
                    $event->stopPropagation();
                };
                $dispatcher->addListener('kernel.request', $listener);
                try {
                    $client->request('GET', '/not-existent');
                } finally {
                    $dispatcher->removeListener('kernel.request', $listener);
                }
                $results[] = $result;
                break;
            case 'request':
                try {
                    $client->request($step[1], $step[2], $step[3], [], $step[4], $step[5] ?? null);
                    $response = $client->getResponse();
                    $results[] = [
                        $response->getStatusCode(),
                        $response->getContent(),
                        $response->headers->get('location'),
                        array_map(static fn ($c) => [$c->getName(), $c->getValue(), $c->getPath(), $c->getDomain(), $c->isSecure(), $c->isHttpOnly(), $c->getSameSite()], $response->headers->getCookies()),
                    ];
                } catch (Throwable $e) {
                    $results[] = $chain($e);
                }
                break;
        }
    }
    $scenarios[$name] = $results;
    Symfony\Component\Clock\Clock::set(new Symfony\Component\Clock\NativeClock());
    $kernel->getContainer()->get('services_resetter');
    $kernel->shutdown();
}
foreach ($case['kernels'] ?? [] as $key => [$rootConfig, $debug]) {
    $testCase = $case['test_case'];
    // WebTestCase::createClient() runs the kernel in web mode.
    if (isset($case['requests'])) {
        $_SERVER['APP_RUNTIME_MODE'] = 'web=1';
    }
    $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment($testCase), $debug);
    $kernel->boot();
    $container = $kernel->getContainer();
    $property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));
    $kernels[$key] = [
        'container_class' => (fn (): string => $this->getContainerClass())->call($kernel),
        'booted' => ['services' => $property('services'), 'privates' => $property('privates')],
    ];
    if (isset($case['requests'])) {
        $client = $container->get('test.client');
        foreach ($case['requests'] as [$method, $path, $server]) {
            try {
                $client->request($method, $path, [], [], $server);
                $response = $client->getResponse();
                $kernels[$key]['requests'][] = [$method, $path, $response->getStatusCode(), $response->getContent(), $response->headers->get('location')];
            } catch (Throwable $e) {
                $kernels[$key]['requests'][] = [$method, $path, $chain($e)];
            }
        }
    }
    if (isset($case['autowired'])) {
        $services = $container->get('test.service_container')->get('test.autowiring_types.autowired_services');
        $kernels[$key]['access_decision_manager'] = get_class($services->getAccessDecisionManager());
    }
    if (isset($case['aliased_events'])) {
        $dispatcher = $container->get('test.service_container')->get('event_dispatcher');
        $token = static fn (string $name) => new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken(new Symfony\Component\Security\Core\User\InMemoryUser($name, 'password'), 'main');
        $dispatcher->dispatch(new Symfony\Component\Security\Core\Event\AuthenticationSuccessEvent($token('John')), Symfony\Component\Security\Core\AuthenticationEvents::AUTHENTICATION_SUCCESS);
        $dispatcher->dispatch(new Symfony\Component\Security\Http\Event\InteractiveLoginEvent(new Symfony\Component\HttpFoundation\Request(), $token('John')), Symfony\Component\Security\Http\SecurityEvents::INTERACTIVE_LOGIN);
        $dispatcher->dispatch(new Symfony\Component\Security\Http\Event\SwitchUserEvent(new Symfony\Component\HttpFoundation\Request(), new Symfony\Component\Security\Core\User\InMemoryUser('John', 'password'), $token('Alice')), Symfony\Component\Security\Http\SecurityEvents::SWITCH_USER);
        $kernels[$key]['called_methods'] = $container->get('test.service_container')->get('test_subscriber')->calledMethods;
    }
    $container->get('services_resetter');
    $kernel->shutdown();
}

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/var/') && !str_starts_with($class['file'] ?? '', '/jose/') && 'Tokens' !== $class['name'] && mb_check_encoding($class['name'], 'UTF-8'),
    )),
    'functions' => get_defined_functions()['internal'],
    'kernels' => $kernels,
    'scenarios' => $scenarios,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
