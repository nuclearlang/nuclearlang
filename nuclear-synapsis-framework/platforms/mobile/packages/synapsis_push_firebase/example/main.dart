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
