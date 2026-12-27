/// Push through Pushwoosh.
library;

import 'dart:async';
import 'dart:convert';

import 'package:pushwoosh_flutter/pushwoosh_flutter.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// Push through Pushwoosh: `PushwooshPush(appCode = "XXXXX-XXXXX")`. On Android it delivers through the Firebase
/// project of config.nuc (`firebase(...)`). A topic is a tag of the device with the value `true`.
class PushwooshPush extends PushAdapter {
  PushwooshPush({super.connectionName, required this.appCode});

  final String appCode;

  final List<StreamSubscription<Object?>> _subscriptions = [];
  PushListener? _listener;

  static AppNotification _notification(PushEvent e) {
    final m = e.pushwooshMessage;
    // the data the sender added: an object, or its JSON text
    Object? custom = m.customData;
    if (custom is String) {
      try {
        custom = jsonDecode(custom);
      } on FormatException {
        custom = {'data': custom};
      }
    }
    return AppNotification.push(title: m.title, body: m.message, data: custom is Map ? custom : null);
  }

  @override
  Future<void> start(PushListener listener) async {
    _listener = listener;
    Pushwoosh.initialize({'app_id': appCode});
    _subscriptions
      ..add(Pushwoosh.getInstance.onPushReceived.listen((e) => listener.received(_notification(e))))
      ..add(Pushwoosh.getInstance.onPushAccepted.listen((e) => listener.opened(_notification(e))));
  }

  /// Pushwoosh asks for the permission and registers the device in one step: it has a token when it is granted.
  @override
  Future<bool> requestPermission() async {
    final token = await Pushwoosh.getInstance.registerForPushNotifications();
    if (token == null || token.isEmpty) return false;
    _listener?.tokenChanged(token);
    return true;
  }

  @override
  Future<String?> token() => Pushwoosh.getInstance.getPushToken;

  @override
  Future<void> subscribe(String topic) => Pushwoosh.getInstance.setTags({topic: true});

  @override
  Future<void> unsubscribe(String topic) => Pushwoosh.getInstance.setTags({topic: false});

  @override
  Future<void> stop() async {
    for (final s in _subscriptions) {
      await s.cancel();
    }
    _subscriptions.clear();
    _listener = null;
  }
}
