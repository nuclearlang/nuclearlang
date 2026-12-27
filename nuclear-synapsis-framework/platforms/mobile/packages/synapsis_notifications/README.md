# synapsis_notifications

Notifications for Flutter apps: local ones (shown, scheduled, repeated) and push through the provider you choose, with
the same code for all of them. It is part of [synapsis](https://pub.dev/packages/synapsis), the Flutter runtime of
[NuclearLang](https://nuclearlang.github.io), the language that becomes TypeScript, Dart and Python.

**[Website](https://nuclearlang.github.io)** ·
**[Reference](https://nuclearlang.github.io/mobile/reference/mobile)** ·
**[Repository](https://github.com/nuclearlang/nuclearlang)** ·
**[Issues](https://github.com/nuclearlang/nuclearlang/issues)**

## Use it

```sh
flutter pub add synapsis synapsis_notifications
```

```dart
import 'package:flutter/material.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

class AppSetup extends AppConfig {
  @override
  final List<Connection> connections = [];

  @override
  final List<Global> globals = [Events(), NotificationManager(channel: 'Reminders')];
}

Future<void> remind() async {
  final notifications = Synapsis.di<NotificationManager>();
  if (!await notifications.requestPermission()) return;
  await notifications.show(const AppNotification(id: 1, title: 'Saved', body: 'We will remind you tomorrow'));
  await notifications.schedule(
    const AppNotification(id: 2, title: 'Good morning', body: 'Your day is ready'),
    DateTime.now().add(const Duration(days: 1)),
    repeat: Repeat.daily,
  );
}

Future<void> main() async {
  await Synapsis.start(AppSetup());
  Events.subscribe<NotificationOpened>((e) => debugPrint('opened: ${e.notification.title}'));
  runApp(const MaterialApp(
    home: Scaffold(body: Center(child: FilledButton(onPressed: remind, child: Text('Remind me')))),
  ));
}
```

## Push

Each provider is a package of its own, so an app carries only the one it uses:

| Package | Provider |
|---|---|
| [synapsis_push_firebase](https://pub.dev/packages/synapsis_push_firebase) | Firebase Cloud Messaging, Amazon SNS |
| [synapsis_push_onesignal](https://pub.dev/packages/synapsis_push_onesignal) | OneSignal |
| [synapsis_push_airship](https://pub.dev/packages/synapsis_push_airship) | Airship |
| [synapsis_push_pushwoosh](https://pub.dev/packages/synapsis_push_pushwoosh) | Pushwoosh |

Any other provider: extend `PushAdapter` and list it in the connections.

## What it needs

The native set-up of
[flutter_local_notifications](https://pub.dev/packages/flutter_local_notifications) (on Android: desugaring, the
permissions and its receivers). In an app made with NuclearLang, `plugins(notifications = true)` in `config.nuc` and
`nuclear build` write it.

## Tests

`package:synapsis_notifications/testing.dart` has `NotificationsTest`: what the app showed, and what the user taps.

## License

Apache-2.0
