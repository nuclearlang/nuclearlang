import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';
import 'package:synapsis_push_firebase/synapsis_push_firebase.dart';

/// The push provider is a connection, as a database is in a backend; NotificationManager uses the one it finds.
class ProjectConfig extends AppConfig {
  @override
  final List<Connection> connections = [FirebasePush()];
  @override
  final List<Global> globals = [Events(), NotificationManager(channel: 'Reminders')];
}
