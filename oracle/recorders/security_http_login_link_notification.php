<?php
// symfony/security-http LoginLink/LoginLinkNotification vectors
// (scripts/record.sh security-http-login-link-notification) for
// crates/security-http/tests/data/login_link_notification.json: the SMS
// message (phone, subject) for links that expire after the given number
// of seconds, and the e-mail (to, subject, the NotificationEmail context's
// content and action) with and without the notification's own content.
// NotificationEmail's constructor only checks that the CSS Inliner and
// Inky Twig extensions exist (upstream/ has neither), so empty classes of
// those names are declared; they render nothing here. The recipient's
// address needs egulias/email-validator, from $EGULIAS_DIR (default: the
// symfony/demo copy the oracle mounts; recorded with 4.0.5).

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/security-http', ['symfony/notifier', 'symfony/twig-bridge', 'symfony/mailer', 'symfony/mime']);

use Symfony\Component\Notifier\Recipient\Recipient;
use Symfony\Component\Security\Http\LoginLink\LoginLinkDetails;
use Symfony\Component\Security\Http\LoginLink\LoginLinkNotification;

$egulias = getenv('EGULIAS_DIR') ?: '/demo/vendor/egulias/email-validator';
spl_autoload_register(static function (string $class) use ($egulias): void {
    foreach ([
        'Doctrine\\Common\\Lexer\\' => '/work/upstream/doctrine/lexer/src/',
        'Egulias\\EmailValidator\\' => $egulias.'/src/',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix) && is_file($file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php')) {
            require $file;
        }
    }
});

eval('namespace Twig\\Extra\\CssInliner; class CssInlinerExtension {}');
eval('namespace Twig\\Extra\\Inky; class InkyExtension {}');

$url = 'https://example.com/login_check?user=weaverryan&expires=1234&hash=abc';
$recipient = new Recipient('ryan@example.com', '+15551234567');

$sms = [];
foreach ([30, 59, 60, 61, 119, 600, 3599, 3600, 3601, 7199, 7200, 86400, -30, -90] as $seconds) {
    $details = new LoginLinkDetails($url, new \DateTimeImmutable('@'.(time() + $seconds)));
    $message = (new LoginLinkNotification($details, 'Welcome!'))->asSmsMessage($recipient);
    $sms[] = ['seconds' => $seconds, 'phone' => $message->getPhone(), 'subject' => $message->getSubject()];
}

// Load the classes first: a second that passes meanwhile takes a minute off.
(new LoginLinkNotification(new LoginLinkDetails($url, new \DateTimeImmutable()), 'Sign in!'))->asEmailMessage($recipient);

$email = [];
foreach (['' => 600, 'Hello there' => 600] as $content => $seconds) {
    $details = new LoginLinkDetails($url, new \DateTimeImmutable('@'.(time() + $seconds)));
    $notification = new LoginLinkNotification($details, 'Sign in!');
    if ('' !== $content) {
        $notification->content($content);
    }
    $message = $notification->asEmailMessage($recipient)->getMessage();
    $context = $message->getContext();
    $email[] = [
        'content' => $content,
        'seconds' => $seconds,
        'to' => array_map(fn ($a) => $a->toString(), $message->getTo()),
        'subject' => $message->getSubject(),
        'context_content' => $context['content'],
        'action_text' => $context['action_text'],
        'action_url' => $context['action_url'],
        'importance' => $context['importance'],
    ];
}

echo json_encode(['url' => $url, 'sms' => $sms, 'email' => $email], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
