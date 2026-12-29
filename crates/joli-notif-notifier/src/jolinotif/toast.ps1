$body = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{body}'));
$title = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{title}'));
$icon = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{icon}'));

[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null;

$template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastImageAndText01);

$textNodes = $template.GetElementsByTagName("text");
$textNodes.Item(0).AppendChild(
    $template.CreateTextNode($body)
) | Out-Null;

$imageNodes = $template.GetElementsByTagName("image");

if ($icon -ne '') {
    $imageNodes.Item(0).SetAttribute("src", $icon) | Out-Null;
}

$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($title);
$notifier.Show([Windows.UI.Notifications.ToastNotification]::new($template))
