# synapsis_push_airship

Push notifications through Airship, for Flutter apps with
[synapsis_notifications](https://pub.dev/packages/synapsis_notifications). It is part of [synapsis](https://pub.dev/packages/synapsis), the Flutter runtime of
[NuclearLang](https://nuclearlang.github.io), the language that becomes TypeScript, Dart and Python.

**[Website](https://nuclearlang.github.io)** ·
**[Reference](https://nuclearlang.github.io/mobile/reference/mobile)** ·
**[Repository](https://github.com/nuclearlang/nuclearlang)** ·
**[Issues](https://github.com/nuclearlang/nuclearlang/issues)**

## Use it

```sh
flutter pub add synapsis synapsis_notifications synapsis_push_airship
```

The provider is one connection of the app; the rest of the code does not name it:

```dart
import 'package:flutter/material.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';
import 'package:synapsis_push_airship/synapsis_push_airship.dart';

class AppSetup extends AppConfig {
  @override
  final List<Connection> connections = [AirshipPush(appKey: 'my-key', appSecret: 'my-app-secret')];

  @override
  final List<Global> globals = [Events(), NotificationManager(channel: 'News')];
}

Future<void> main() async {
  await Synapsis.start(AppSetup());
  Events.subscribe<NotificationOpened>((e) => debugPrint('opened: ${e.notification.title}'));
  runApp(MaterialApp(
    home: Scaffold(
      body: Center(
        child: FilledButton(
          onPressed: () async {
            final notifications = Synapsis.di<NotificationManager>();
            if (await notifications.requestPermission()) await notifications.subscribe('news');
          },
          child: const Text('Receive the news'),
        ),
      ),
    ),
  ));
}
```

`NotificationManager` asks for the permission, gives the `token()` and subscribes to topics. `NotificationReceived`,
`NotificationOpened` and `PushTokenChanged` are the events. A notification with a `route` in its data opens that screen
in an app made with NuclearLang.

## What it needs

- **iOS 16 or later**, with the push capability and the `remote-notification` background mode.
- **Android 8 (API 26) or later**; it delivers through the Firebase project of the native app.
- **The secret** is the app's, never the master secret. `europe: true` for a project in the European cloud.
- **A topic** is a tag of the device's channel.
- The native set-up of [synapsis_notifications](https://pub.dev/packages/synapsis_notifications).

## In NuclearLang

`nuclear build` writes the native set-up of both platforms:

```text
// config.nuc
plugins(airshipPush = true)

// the connections of the project config
AirshipPush(appKey = "my-key", appSecret = "my-app-secret")
```

## License

Apache-2.0
