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
