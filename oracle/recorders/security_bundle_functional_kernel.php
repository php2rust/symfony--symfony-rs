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
// remember-me cookie, and of the cookie as a link); ['same_cookie', name]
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
// SecurityTest's own classes (UserWithoutEquatable, the controllers) are
// declared from the end of SecurityTest.php: the test class itself needs
// PHPUnit, which is not installed.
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
        'kernels' => ['config_form_login.yml' => ['config_form_login.yml', false]],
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
        ],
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

        return ['requires' => ['symfony/twig-bundle', 'symfony/expression-language', 'symfony/serializer'], 'scenarios' => $scenarios];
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
            'testCasSuccess' => ['AccessToken', 'config_cas.yml', [['cas_mock'], ...$get('/foo?ticket=PGTIOU-84678-8a9d')]],
        ];

        return ['requires' => ['symfony/serializer', 'symfony/http-client'], 'scenarios' => $scenarios];
    })(),
    'JsonLoginLdapTest' => [
        'requires' => ['symfony/ldap'],
        'scenarios' => [
            'testKernelBoot' => ['JsonLoginLdap', 'config.yml', []],
            'testDefaultJsonLdapLoginSuccess' => ['JsonLoginLdap', 'config.yml', [
                ['ldap_stub'],
                ['request', 'POST', '/login', [], ['CONTENT_TYPE' => 'application/json'], '{"user": {"login": "spomky", "password": "foo"}}'],
            ], true],
        ],
    ],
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
if ('SecurityTest' === $testClass) {
    $source = file_get_contents(FUNCTIONAL.'/SecurityTest.php');
    $header = substr($source, strpos($source, 'namespace '), strpos($source, 'class SecurityTest') - strpos($source, 'namespace '));
    eval($header.substr($source, strpos($source, 'final class UserWithoutEquatable')));
}

// AbstractWebTestCase::getVarDir() and the default environment.
$varDir = 'SB'.$testClass;
$environment = static fn (string $testCase): string => strtolower($varDir.$testCase);
$tmp = sys_get_temp_dir().'/'.$varDir;
$root = static fn (string $s): string => str_replace([$tmp, $app, '/work/upstream'], ['ROOT/var', 'ROOT/project', 'ROOT/vendor'], $s);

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

$kernels = [];
$scenarios = [];
foreach ($case['scenarios'] ?? [] as $name => $scenario) {
    [$testCase, $rootConfig, $steps] = $scenario;
    $debug = $scenario[3] ?? false;
    $_SERVER['APP_RUNTIME_MODE'] = 'web=1';
    $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment($testCase), $debug);
    $loginLink = null;
    $savedCookie = null;
    if (class_exists(Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\RememberMeBundle\Security\UserChangingUserProvider::class, false)) {
        Symfony\Bundle\SecurityBundle\Tests\Functional\Bundle\RememberMeBundle\Security\UserChangingUserProvider::$changePassword = false;
    }
    try {
        $kernel->boot();
    } catch (Throwable $e) {
        // A kernel that does not boot: the error chain is the scenario's
        // only result.
        $scenarios[$name] = [$chain($e)];
        continue;
    }
    $client = $kernel->getContainer()->get('test.client');
    $clients = [$client];
    $results = [];
    foreach ($steps as $step) {
        switch ($step[0]) {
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
                $client->followRedirects(true);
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
                $kernel->shutdown();
                $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment($testCase), $debug);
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
                $client->loginUser(new Symfony\Component\Security\Core\User\InMemoryUser($step[1], $step[2], $step[3]), $step[4]);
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
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/var/'),
    )),
    'functions' => get_defined_functions()['internal'],
    'kernels' => $kernels,
    'scenarios' => $scenarios,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
