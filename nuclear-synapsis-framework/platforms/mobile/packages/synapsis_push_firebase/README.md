# synapsis_push_firebase

Push notifications through Firebase Cloud Messaging, and Amazon SNS with its token, for Flutter apps with
[synapsis_notifications](https://pub.dev/packages/synapsis_notifications). It is part of [synapsis](https://pub.dev/packages/synapsis), the Flutter runtime of
[NuclearLang](https://nuclearlang.github.io), the language that becomes TypeScript, Dart and Python.

**[Website](https://nuclearlang.github.io)** ·
**[Reference](https://nuclearlang.github.io/mobile/reference/mobile)** ·
**[Repository](https://github.com/nuclearlang/nuclearlang)** ·
**[Issues](https://github.com/nuclearlang/nuclearlang/issues)**

## Use it

```sh
flutter pub add synapsis synapsis_notifications synapsis_push_firebase
```

The provider is one connection of the app; the rest of the code does not name it:

```dart
import 'package:flutter/material.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';
import 'package:synapsis_push_firebase/synapsis_push_firebase.dart';

class AppSetup extends AppConfig {
  @override
  final List<Connection> connections = [FirebasePush()];

  @override
  final List<Global> globals = [Events(), NotificationManager(channel: 'News')];
}

Future<void> main() async {
  // iOS reads the Firebase project from here; Android, from its native project (google-services.json)
  FirebasePush.settings = const {
    'projectId': 'my-project',
    'senderId': '1234567890',
    'iosAppId': '1:1234567890:ios:abc',
    'iosApiKey': 'my-ios-api-key',
  };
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

- **iOS 15 or later**, with the push capability and the `remote-notification` background mode. `FirebasePush.settings`
  gives the Firebase project.
- **Android** reads the project from the native app (`google-services.json`).
- **Amazon SNS**: use `AwsPush(path: 'push/devices')` in place of `FirebasePush()`, beside the `Http` connection of your
  backend. The app gives its token to the backend (`POST push/devices`), which holds the AWS credentials.
- The native set-up of [synapsis_notifications](https://pub.dev/packages/synapsis_notifications).

## In NuclearLang

`nuclear build` writes the native set-up of both platforms:

```text
// config.nuc
plugins(firebasePush = true)

// the connections of the project config
FirebasePush()
```

## License

Apache-2.0
