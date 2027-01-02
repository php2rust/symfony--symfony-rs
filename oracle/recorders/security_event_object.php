<?php
// The events of the security component, and the passport with its badges, as
// a listener in PHP uses them (scripts/record.sh security-events). Each case
// makes an event and calls its methods, or those of an object that it gives
// ("via"); the record has the calls and what each of them gives, so
// crates/security-http/tests/event_object_recorded.rs makes the same calls by
// name.
//
//   php security_event_object.php

require '/demo/vendor/autoload.php';

use Symfony\Component\HttpFoundation\RedirectResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\Security\Core\Authentication\Token\TokenInterface;
use Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken;
use Symfony\Component\Security\Core\Event\AuthenticationEvent;
use Symfony\Component\Security\Core\Event\AuthenticationSuccessEvent;
use Symfony\Component\Security\Core\Exception\BadCredentialsException;
use Symfony\Component\Security\Core\Exception\UserNotFoundException;
use Symfony\Component\Security\Core\User\InMemoryUser;
use Symfony\Component\Security\Core\User\UserInterface;
use Symfony\Component\Security\Http\Authenticator\AbstractAuthenticator;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\CsrfTokenBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\PasswordUpgradeBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\RememberMeBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\UserBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Credentials\PasswordCredentials;
use Symfony\Component\Security\Http\Authenticator\Passport\Passport;
use Symfony\Component\Security\Http\Event\AuthenticationTokenCreatedEvent;
use Symfony\Component\Security\Http\Event\CheckPassportEvent;
use Symfony\Component\Security\Http\Event\CheckRefreshedUserEvent;
use Symfony\Component\Security\Http\Event\InteractiveLoginEvent;
use Symfony\Component\Security\Http\Event\LoginFailureEvent;
use Symfony\Component\Security\Http\Event\LoginSuccessEvent;
use Symfony\Component\Security\Http\Event\LogoutEvent;
use Symfony\Component\Security\Http\Event\OidcAuthorizationRequestEvent;
use Symfony\Component\Security\Http\Event\SwitchUserEvent;
use Symfony\Component\Security\Http\Event\TokenDeauthenticatedEvent;

$authenticator = new class extends AbstractAuthenticator {
    public function supports(Request $request): ?bool
    {
        return true;
    }

    public function authenticate(Request $request): Passport
    {
        throw new LogicException();
    }

    public function onAuthenticationSuccess(Request $request, TokenInterface $token, string $firewallName): ?Response
    {
        return null;
    }

    public function onAuthenticationFailure(Request $request, Symfony\Component\Security\Core\Exception\AuthenticationException $exception): ?Response
    {
        return null;
    }
};
$request = Request::create('/page');
$user = static fn (string $name) => new InMemoryUser($name, 'hash', ['ROLE_USER']);
$token = static fn (string $name) => new UsernamePasswordToken($user($name), 'main', ['ROLE_USER']);
$passport = static fn () => new Passport(new UserBadge('anna', $user, ['a' => 1]), new PasswordCredentials('secret'), [
    new RememberMeBadge(['p' => 1]), new CsrfTokenBadge('login', 'value'), new PasswordUpgradeBadge('secret'),
]);
$success = static fn () => new LoginSuccessEvent($authenticator, $passport(), $token('anna'), $request, null, 'main', $token('old'));
$stop = [['isPropagationStopped'], ['stopPropagation'], ['isPropagationStopped']];
$badge = static fn (string $class) => [['getPassport'], ['getBadge', $class]];

// [the event, the calls, the calls that give the object]; '@...' is an
// argument that is an object
$cases = [
    'logout' => [static fn () => new LogoutEvent($request, $token('anna')), [['getRequest'], ['getToken'], ['getResponse'], ['setResponse', '@redirect'], ['getResponse'], ['setResponse', 'text'], ...$stop]],
    'logout_without_a_token' => [static fn () => new LogoutEvent($request, null), [['getToken'], ['setResponse', null]]],
    'interactive_login' => [static fn () => new InteractiveLoginEvent($request, $token('anna')), [['getRequest'], ['getAuthenticationToken'], ...$stop]],
    'switch_user' => [static fn () => new SwitchUserEvent($request, $user('other'), $token('anna')), [['getRequest'], ['getTargetUser'], ['getToken'], ['setToken', '@token'], ['getToken'], ['setToken', 'text'], ...$stop]],
    'login_success' => [$success, [['getPassport'], ['getUser'], ['getAuthenticatedToken'], ['getPreviousToken'], ['getRequest'], ['getFirewallName'], ['getResponse'], ['setResponse', '@redirect'], ['getResponse'], ['setResponse', null], ['getResponse'], ['setResponse', 'text'], ...$stop]],
    'login_failure' => [static fn () => new LoginFailureEvent(new BadCredentialsException('first'), $authenticator, $request, null, 'main'), [['getException'], ['getPassport'], ['getRequest'], ['getFirewallName'], ['getResponse'], ['setResponse', '@redirect'], ['getResponse'], ...$stop]],
    'login_failure_with_a_passport' => [static fn () => new LoginFailureEvent(new BadCredentialsException('first'), $authenticator, $request, new Response('first'), 'main', $passport()), [['getPassport'], ['getResponse']]],
    'check_passport' => [static fn () => new CheckPassportEvent($authenticator, $passport()), [['getPassport'], ...$stop]],
    'token_created' => [static fn () => new AuthenticationTokenCreatedEvent($token('anna'), $passport()), [['getAuthenticatedToken'], ['setAuthenticatedToken', '@token'], ['getAuthenticatedToken'], ['setAuthenticatedToken', 1], ['getPassport'], ...$stop]],
    'check_refreshed_user' => [static fn () => new CheckRefreshedUserEvent($token('anna'), $user('before'), $user('after'), false), [['getToken'], ['getOriginalUser'], ['getRefreshedUser'], ['isUserChanged'], ['getException'], ['setUserChanged', true, '@exception'], ['isUserChanged'], ['getException'], ['setUserChanged', true, 'text'], ['setUserChanged', false], ['isUserChanged'], ['getException'], ...$stop]],
    'token_deauthenticated' => [static fn () => new TokenDeauthenticatedEvent($token('anna'), $request, 'changed', ['App\Provider'], new UserNotFoundException('gone')), [['getOriginalToken'], ['getRequest'], ['getReason'], ['getProviderClasses'], ['getException'], ...$stop]],
    'oidc_request' => [static fn () => new OidcAuthorizationRequestEvent($request, 'main', ['scope' => 'openid']), [['getRequest'], ['getFirewallName'], ['getParams'], ['setParam', 'prompt', 'login'], ['getParams'], ['removeParam', 'scope'], ['getParams'], ['setParams', ['a' => 'b']], ['getParams'], ['setParams', 'text']]],
    'authentication' => [static fn () => new AuthenticationEvent($token('anna')), [['getAuthenticationToken'], ...$stop]],
    'authentication_success' => [static fn () => new AuthenticationSuccessEvent($token('anna')), [['getAuthenticationToken'], ...$stop]],
    'passport' => [$success, [['getUser'], ['hasBadge', UserBadge::class], ['hasBadge', 'App\Badge'], ['getBadge', UserBadge::class], ['getBadge', 'App\Badge'], ['getBadges'], ['getAttribute', 'a'], ['getAttribute', 'a', 'default'], ['setAttribute', 'a', [1]], ['getAttribute', 'a'], ['getAttributes']], [['getPassport']]],
    'user_badge' => [$success, [['getUserIdentifier'], ['getAttributes'], ['getUser'], ['isResolved']], $badge(UserBadge::class)],
    'credentials' => [$success, [['isResolved'], ['getPassword'], ['markResolved'], ['isResolved'], ['getPassword']], $badge(PasswordCredentials::class)],
    'remember_me_badge' => [$success, [['isEnabled'], ['enable'], ['isEnabled'], ['disable'], ['isEnabled'], ['isResolved']], $badge(RememberMeBadge::class)],
    'csrf_badge' => [$success, [['getCsrfTokenId'], ['getCsrfToken'], ['isResolved'], ['markResolved'], ['isResolved']], $badge(CsrfTokenBadge::class)],
    'password_upgrade_badge' => [$success, [['getAndErasePlaintextPassword'], ['getAndErasePlaintextPassword'], ['isResolved']], $badge(PasswordUpgradeBadge::class)],
];

function shown(mixed $value): mixed
{
    return match (true) {
        is_array($value) => array_map(shown(...), $value),
        $value instanceof Response => $value::class.' '.$value->getStatusCode(),
        $value instanceof Request => $value::class.' '.$value->getPathInfo(),
        $value instanceof Throwable => $value::class.' '.$value->getMessage(),
        $value instanceof TokenInterface, $value instanceof UserInterface => $value::class.' '.$value->getUserIdentifier(),
        is_object($value) => $value::class,
        default => $value,
    };
}

$recorded = [];
foreach ($cases as $name => $case) {
    [$make, $calls] = $case;
    $object = $event = $make();
    $via = $case[2] ?? [];
    foreach ($via as $call) {
        $object = $object->{$call[0]}(...array_slice($call, 1));
    }
    $results = [];
    foreach ($calls as $call) {
        $given = array_map(static fn ($argument) => match ($argument) {
            '@redirect' => new RedirectResponse('/other'),
            '@exception' => new BadCredentialsException('second'),
            '@token' => $token('second'),
            default => $argument,
        }, array_slice($call, 1));
        try {
            $result = ['gives' => shown($object->{$call[0]}(...$given))];
        } catch (Throwable $e) {
            $result = ['throws' => $e::class.': '.preg_replace('/, called in .*/', '', $e->getMessage())];
        }
        $results[] = ['method' => $call[0], 'arguments' => array_slice($call, 1)] + $result;
    }
    $recorded[] = ['name' => $name, 'class' => $object::class, 'via' => $via, 'calls' => $results, 'parents' => array_values(class_parents($object))];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
