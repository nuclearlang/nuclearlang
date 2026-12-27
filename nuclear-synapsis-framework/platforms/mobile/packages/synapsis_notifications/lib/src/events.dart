import 'package:synapsis/synapsis.dart';

import 'notification.dart';

/// A push arrived while the app was running.
class NotificationReceived extends AppEvent {
  const NotificationReceived(this.notification);

  factory NotificationReceived.fromJson(Map<String, dynamic> json) =>
      NotificationReceived(AppNotification.fromJson(json));

  final AppNotification notification;

  @override
  String get eventName => 'NotificationReceived';

  @override
  Map<String, dynamic> toJson() => notification.toJson();
}

/// The user tapped a notification, local or push (also the one that started the app).
class NotificationOpened extends AppEvent {
  const NotificationOpened(this.notification);

  final AppNotification notification;
}

/// The provider gave this device another push token: send it to the backend that sends the notifications.
class PushTokenChanged extends AppEvent {
  const PushTokenChanged(this.token);

  final String token;
}
