<?php
// The templates of symfony/twig-bridge's NotificationEmail
// (Resources/views/Email), rendered by BodyRenderer with twig/inky-extra,
// twig/cssinliner-extra and twig/markdown-extra
// (scripts/record.sh twig-bridge-notification-email; mounts the packages
// from php2rust's twig checkout).
//
// Records the bodies of each email of tests/data/notification_emails.json.
//
// Output: crates/twig-bridge/tests/data/notification_email_bodies.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/twig-bridge');
require '/twig-rs/lorenzo/pinky/src/pinky.php';
spl_autoload_register(static function (string $class): void {
    $extra = '/twig-rs/twig/twig/extra/';
    $roots = [
        'Twig\\Extra\\Inky\\' => $extra.'inky-extra/',
        'Twig\\Extra\\CssInliner\\' => $extra.'cssinliner-extra/',
        'Twig\\Extra\\Markdown\\' => $extra.'markdown-extra/',
        'TijsVerkoyen\\CssToInlineStyles\\' => '/twig-rs/tijsverkoyen/css-to-inline-styles/src/',
        'Symfony\\Component\\CssSelector\\' => '/work/upstream/symfony/css-selector/',
        'League\\CommonMark\\' => '/twig-rs/league/commonmark/src/',
        'League\\Config\\' => '/twig-rs/league/config/src/',
    ];
    foreach ($roots as $prefix => $directory) {
        $file = $directory.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (str_starts_with($class, $prefix) && is_file($file)) {
            require $file;

            return;
        }
    }
});

use Symfony\Bridge\Twig\Mime\BodyRenderer;
use Symfony\Bridge\Twig\Mime\NotificationEmail;
use Symfony\Component\Mime\HtmlToTextConverter\DefaultHtmlToTextConverter;
use Twig\Environment;
use Twig\Extra\CssInliner\CssInlinerExtension;
use Twig\Extra\Inky\InkyExtension;
use Twig\Extra\Markdown\MarkdownExtension;
use Twig\Extra\Markdown\MarkdownInterface;
use Twig\Extra\Markdown\MarkdownRuntime;
use Twig\Loader\FilesystemLoader;
use Twig\RuntimeLoader\FactoryRuntimeLoader;

$loader = new FilesystemLoader();
$loader->addPath('/work/upstream/symfony/twig-bridge/Resources/views/Email', 'email');
$twig = new Environment($loader);
$twig->addExtension(new CssInlinerExtension());
$twig->addExtension(new InkyExtension());
$twig->addExtension(new MarkdownExtension());
$twig->addRuntimeLoader(new FactoryRuntimeLoader([
    // The converter of the application: the test uses the same one.
    MarkdownRuntime::class => static fn () => new MarkdownRuntime(new class implements MarkdownInterface {
        public function convert(string $body): string
        {
            return '<p>'.preg_replace('/\*\*(.+?)\*\*/', '<strong>$1</strong>', $body)."</p>\n";
        }
    }),
]));
$renderer = new BodyRenderer($twig, [], new DefaultHtmlToTextConverter());

$bodies = [];
$emails = json_decode(file_get_contents('/work/crates/twig-bridge/tests/data/notification_emails.json'), true, flags: JSON_THROW_ON_ERROR);
foreach ($emails as $name => $given) {
    $email = $given['public'] ? NotificationEmail::asPublicEmail() : new NotificationEmail();
    $email->subject($given['subject']);
    $email->theme($given['theme']);
    if (isset($given['markdown'])) {
        $email->markdown($given['markdown']);
    } else {
        $email->content($given['content'], $given['raw']);
    }
    if (isset($given['importance'])) {
        $email->importance($given['importance']);
    }
    if (isset($given['action'])) {
        $email->action(...$given['action']);
    }
    $email->context(['exception' => $given['exception'], ...$given['context']]);
    $renderer->render($email);
    $bodies[$name] = ['text' => $email->getTextBody(), 'html' => $email->getHtmlBody()];
}

echo json_encode($bodies, JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
