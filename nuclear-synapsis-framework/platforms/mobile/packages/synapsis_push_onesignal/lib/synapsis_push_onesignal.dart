/// Push through OneSignal.
library;

import 'package:onesignal_flutter/onesignal_flutter.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// Push through OneSignal: `OneSignalPush(appId = "...")`. A topic is a tag of the user with the value `1`.
class OneSignalPush extends PushAdapter {
  OneSignalPush({super.connectionName, required this.appId});

  final String appId;

  PushListener? _listener;

  static AppNotification _notification(OSNotification n) =>
      AppNotification.push(id: n.notificationId, title: n.title, body: n.body, data: n.additionalData);

  void _received(OSNotificationWillDisplayEvent e) => _listener?.received(_notification(e.notification));

  void _opened(OSNotificationClickEvent e) => _listener?.opened(_notification(e.notification));

  void _changed(OSPushSubscriptionChangedState s) {
    final token = s.current.token;
    if (token != null && token.isNotEmpty && token != s.previous.token) _listener?.tokenChanged(token);
  }

  @override
  Future<void> start(PushListener listener) async {
    _listener = listener;
    await OneSignal.initialize(appId);
    OneSignal.Notifications.addForegroundWillDisplayListener(_received);
    OneSignal.Notifications.addClickListener(_opened);
    OneSignal.User.pushSubscription.addObserver(_changed);
  }

  @override
  Future<bool> requestPermission() => OneSignal.Notifications.requestPermission(false);

  @override
  Future<String?> token() async => OneSignal.User.pushSubscription.token;

  @override
  Future<void> subscribe(String topic) => OneSignal.User.addTagWithKey(topic, '1');

  @override
  Future<void> unsubscribe(String topic) => OneSignal.User.removeTag(topic);

  @override
  Future<void> stop() async {
    OneSignal.Notifications.removeForegroundWillDisplayListener(_received);
    OneSignal.Notifications.removeClickListener(_opened);
    OneSignal.User.pushSubscription.removeObserver(_changed);
    _listener = null;
  }
}
