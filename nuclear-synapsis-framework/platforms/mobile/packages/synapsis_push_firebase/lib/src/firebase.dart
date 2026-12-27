import 'dart:async';

import 'package:firebase_core/firebase_core.dart';
import 'package:firebase_messaging/firebase_messaging.dart';
import 'package:flutter/foundation.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

AppNotification _notification(RemoteMessage m) =>
    AppNotification.push(id: m.messageId, title: m.notification?.title, body: m.notification?.body, data: m.data);

/// A push that arrives with the app behind another one: its event reaches the app if it is still running (the
/// system shows the notification by itself).
@pragma('vm:entry-point')
Future<void> _background(RemoteMessage m) async => Events.publish(NotificationReceived(_notification(m)));

/// Push through Firebase Cloud Messaging. The Firebase project is `firebase(...)` in config.nuc.
class FirebasePush extends PushAdapter {
  FirebasePush({super.connectionName});

  /// `firebase(...)` of config.nuc (the generated `startSynapsis` sets it), for iOS. Android reads it from the native
  /// project, so its services work before the app's code runs.
  static Map<String, String> settings = const {};

  static FirebaseOptions get _iosOptions {
    String value(String name) =>
        settings[name] ?? (throw StateError('config.nuc has no $name: firebase(projectId, senderId, iosAppId, iosApiKey)'));
    return FirebaseOptions(
      apiKey: value('iosApiKey'),
      appId: value('iosAppId'),
      messagingSenderId: value('senderId'),
      projectId: value('projectId'),
    );
  }

  final List<StreamSubscription<Object?>> _subscriptions = [];

  FirebaseMessaging get _messaging => FirebaseMessaging.instance;

  static bool get _ios => defaultTargetPlatform == TargetPlatform.iOS;

  @override
  bool get showsInForeground => _ios;

  @override
  Future<void> start(PushListener listener) async {
    if (Firebase.apps.isEmpty) await Firebase.initializeApp(options: _ios ? _iosOptions : null);
    FirebaseMessaging.onBackgroundMessage(_background);
    await _messaging.setForegroundNotificationPresentationOptions(alert: true, badge: true, sound: true);
    _subscriptions
      ..add(FirebaseMessaging.onMessage.listen((m) => listener.received(_notification(m))))
      ..add(FirebaseMessaging.onMessageOpenedApp.listen((m) => listener.opened(_notification(m))))
      // the token API: registration by installation id is off by default, and Firebase 4 does not have it
      // ignore: deprecated_member_use
      ..add(_messaging.onTokenRefresh.listen(listener.tokenChanged));
    final first = await _messaging.getInitialMessage();
    if (first != null) listener.opened(_notification(first));
  }

  @override
  Future<bool> requestPermission() async {
    final status = (await _messaging.requestPermission()).authorizationStatus;
    return status == AuthorizationStatus.authorized || status == AuthorizationStatus.provisional;
  }

  @override
  Future<String?> token() async {
    // iOS has no token until Apple gives its own, after the first start
    if (_ios && await _messaging.getAPNSToken() == null) return null;
    // ignore: deprecated_member_use
    return _messaging.getToken();
  }

  @override
  Future<void> subscribe(String topic) => _messaging.subscribeToTopic(topic);

  @override
  Future<void> unsubscribe(String topic) => _messaging.unsubscribeFromTopic(topic);

  @override
  Future<void> stop() async {
    for (final s in _subscriptions) {
      await s.cancel();
    }
    _subscriptions.clear();
  }
}
