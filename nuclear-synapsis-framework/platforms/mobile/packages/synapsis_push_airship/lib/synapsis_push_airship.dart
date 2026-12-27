/// Push through Airship.
library;

import 'dart:async';

import 'package:airship_flutter/airship_flutter.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// Push through Airship: `AirshipPush(appKey = "...", appSecret = "...")`. On Android it delivers through the
/// Firebase project of config.nuc (`firebase(...)`). A topic is a tag of the device's channel.
class AirshipPush extends PushAdapter {
  AirshipPush({super.connectionName, required this.appKey, required this.appSecret, this.europe = false});

  final String appKey;

  /// The app's secret, not the master secret (that one never goes in an app).
  final String appSecret;

  /// Whether the Airship project is in its European cloud.
  final bool europe;

  final List<StreamSubscription<Object?>> _subscriptions = [];

  static AppNotification _notification(PushPayload p) =>
      AppNotification.push(id: p.notificationId, title: p.title, body: p.alert, data: p.extras);

  @override
  Future<void> start(PushListener listener) async {
    await Airship.takeOff(
      AirshipConfig(
        defaultEnvironment: ConfigEnvironment(appKey: appKey, appSecret: appSecret),
        site: europe ? Site.eu : Site.us,
      ),
    );
    _subscriptions
      ..add(Airship.push.onPushReceived.listen((e) => listener.received(_notification(e.pushPayload))))
      ..add(Airship.push.onNotificationResponse.listen((e) => listener.opened(_notification(e.pushPayload))))
      ..add(Airship.push.onPushTokenReceived.listen((e) => listener.tokenChanged(e.pushToken)));
  }

  @override
  Future<bool> requestPermission() async => await Airship.push.enableUserNotifications() ?? false;

  @override
  Future<String?> token() => Airship.push.registrationToken;

  @override
  Future<void> subscribe(String topic) => Airship.channel.addTags([topic]);

  @override
  Future<void> unsubscribe(String topic) => Airship.channel.removeTags([topic]);

  @override
  Future<void> stop() async {
    for (final s in _subscriptions) {
      await s.cancel();
    }
    _subscriptions.clear();
  }
}
