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
