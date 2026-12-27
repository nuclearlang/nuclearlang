import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:flutter_timezone/flutter_timezone.dart';
import 'package:get_it/get_it.dart';
import 'package:synapsis/synapsis.dart';
import 'package:timezone/data/latest_all.dart' as zones;
import 'package:timezone/timezone.dart' as tz;

import 'adapter.dart';
import 'events.dart';
import 'local.dart';
import 'notification.dart';
import 'push_test.dart';

/// How often a scheduled notification is shown again, at the same local time.
enum Repeat { none, daily, weekly }

/// The notifications of the app: a global service of the project config (`globals`). It shows and schedules local
/// ones, and receives push through the [PushAdapter] of the connections, if there is one.
class NotificationManager extends Global implements PushListener {
  NotificationManager({
    this.channel = 'General',
    this.showInForeground = true,
    @visibleForTesting LocalNotifications? local,
    @visibleForTesting PushAdapter? adapter,
  }) : _local = local ?? DeviceNotifications(channel),
       _given = adapter;

  /// The name of the app's channel in Android's settings.
  final String channel;

  /// Whether a push that arrives with the app open is shown too, for a provider that does not show it.
  final bool showInForeground;

  final LocalNotifications _local;
  final PushAdapter? _given;
  PushAdapter? _push;

  /// How a notification's route is opened (the generated `startSynapsis` gives the app's router).
  static void Function(String route)? openRoute;

  /// Providers push to phones; on the web and on a desktop the app has only its local notifications.
  static bool get _phone =>
      !kIsWeb && (defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS);

  PushAdapter get _adapter =>
      _push ??
      (throw StateError(
        'the app has no push provider: enable one in config.nuc (plugins(firebasePush = true)) and list it in the '
        'connections of the project config (FirebasePush())',
      ));

  @override
  void register(GetIt di) => di.registerSingleton<NotificationManager>(this);

  @override
  Future<void> init() async {
    Events.decoder('NotificationReceived', NotificationReceived.fromJson);
    await _local.start(opened);
    _push = _given ?? Synapsis.connections.whereType<PushAdapter>().firstOrNull;
    try {
      if (_phone) await _push?.start(this);
    } catch (e, stack) {
      // an app without its push still opens: no network, no Google services, a wrong key
      Log.e('the push provider did not start', error: e, stackTrace: stack);
    }
  }

  @override
  Future<void> dispose() async {
    if (_phone) await _push?.stop();
    _push = null;
  }

  @override
  Global forTests() => 
      NotificationManager(channel: channel, showInForeground: showInForeground, local: MemoryNotifications(), adapter: TestPush());

  /// Asks the user for the permission to notify; whether it is granted. Ask when the user can see why.
  Future<bool> requestPermission() =>
      (_phone ? _push?.requestPermission() : null) ?? _local.requestPermission();

  /// The push token of this device, null while the provider has not given one.
  Future<String?> token() async => _phone ? await _adapter.token() : null;

  Future<void> subscribe(String topic) async => _phone ? await _adapter.subscribe(topic) : null;

  Future<void> unsubscribe(String topic) async => _phone ? await _adapter.unsubscribe(topic) : null;

  /// Shows [notification] now.
  Future<void> show(AppNotification notification) => _local.show(notification);

  /// Shows [notification] at [at], also with the app closed; [repeat] shows it again at that local time.
  Future<void> schedule(AppNotification notification, DateTime at, {Repeat repeat = Repeat.none}) {
    if (repeat == Repeat.none && !at.isAfter(DateTime.now())) {
      throw ArgumentError.value(at, 'at', 'a notification is scheduled in the future');
    }
    return _local.schedule(notification, at, repeat);
  }

  /// Takes away the notification [id], shown or scheduled.
  Future<void> cancel(int id) => _local.cancel(id);

  Future<void> cancelAll() => _local.cancelAll();

  /// The notifications scheduled and not shown yet.
  Future<List<AppNotification>> scheduled() => _local.scheduled();

  @override
  void received(AppNotification notification) {
    if (showInForeground && !(_push?.showsInForeground ?? true) && '${notification.title}${notification.body}' != '') {
      unawaited(show(notification));
    }
    Events.publish(NotificationReceived(notification));
  }

  String? _tapped;
  DateTime _tappedAt = DateTime(0);

  @override
  void opened(AppNotification notification) {
    // Android gives the tap that starts a closed app twice: as what launched it and as a tap
    final key = jsonEncode(notification.toJson());
    final now = DateTime.now();
    if (key == _tapped && now.difference(_tappedAt) < const Duration(seconds: 2)) return;
    _tapped = key;
    _tappedAt = now;
    // the one that started the app arrives before its first screen
    WidgetsBinding.instance.addPostFrameCallback((_) {
      Events.publish(NotificationOpened(notification));
      final route = notification.route;
      if (route == null) return;
      // what arrives from outside opens only a screen of the app
      if (!route.startsWith('/') || route.startsWith('//')) return Log.w('a notification has a route that is not one of the app');
      openRoute?.call(route);
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  @override
  void tokenChanged(String token) => Events.publish(PushTokenChanged(token));
}

/// The notifications of the device, through `flutter_local_notifications`.
class DeviceNotifications implements LocalNotifications {
  DeviceNotifications(this.channel);

  final String channel;
  final _plugin = FlutterLocalNotificationsPlugin();

  NotificationDetails get _details => NotificationDetails(
    android: AndroidNotificationDetails('synapsis', channel, importance: Importance.high, priority: Priority.high),
    iOS: const DarwinNotificationDetails(),
    macOS: const DarwinNotificationDetails(),
  );

  @override
  Future<void> start(void Function(AppNotification notification) opened) async {
    zones.initializeTimeZones();
    try {
      tz.setLocalLocation(tz.getLocation((await FlutterTimezone.getLocalTimezone()).identifier));
    } catch (e) {
      Log.w('the time zone of the device is unknown: scheduled notifications use UTC ($e)');
    }
    void tapped(NotificationResponse? r) {
      final payload = r?.payload;
      if (payload != null) opened(AppNotification.fromJson(jsonDecode(payload) as Map<String, dynamic>));
    }

    // the permission is asked by requestPermission, never when the app starts
    const darwin = DarwinInitializationSettings(
      requestAlertPermission: false,
      requestBadgePermission: false,
      requestSoundPermission: false,
    );
    await _plugin.initialize(
      settings: InitializationSettings(
        android: const AndroidInitializationSettings('@mipmap/ic_launcher'),
        iOS: darwin,
        macOS: darwin,
        linux: LinuxInitializationSettings(defaultActionName: channel),
      ),
      onDidReceiveNotificationResponse: tapped,
    );
    if (kIsWeb || defaultTargetPlatform == TargetPlatform.linux) return;
    final launch = await _plugin.getNotificationAppLaunchDetails();
    if (launch?.didNotificationLaunchApp ?? false) tapped(launch!.notificationResponse);
  }

  @override
  Future<bool> requestPermission() async =>
      await _plugin
          .resolvePlatformSpecificImplementation<AndroidFlutterLocalNotificationsPlugin>()
          ?.requestNotificationsPermission() ??
      await _plugin
          .resolvePlatformSpecificImplementation<IOSFlutterLocalNotificationsPlugin>()
          ?.requestPermissions(alert: true, badge: true, sound: true) ??
      await _plugin
          .resolvePlatformSpecificImplementation<MacOSFlutterLocalNotificationsPlugin>()
          ?.requestPermissions(alert: true, badge: true, sound: true) ??
      true;

  @override
  Future<void> show(AppNotification n) => _plugin.show(
    id: n.id,
    title: n.title,
    body: n.body,
    notificationDetails: _details,
    payload: jsonEncode(n.toJson()),
  );

  @override
  Future<void> schedule(AppNotification n, DateTime at, Repeat repeat) => _plugin.zonedSchedule(
    id: n.id,
    title: n.title,
    body: n.body,
    scheduledDate: tz.TZDateTime.from(at, tz.local),
    notificationDetails: _details,
    // inexact: Android gives exact alarms only to clocks and calendars, with a permission of their own
    androidScheduleMode: AndroidScheduleMode.inexactAllowWhileIdle,
    payload: jsonEncode(n.toJson()),
    matchDateTimeComponents: switch (repeat) {
      Repeat.none => null,
      Repeat.daily => DateTimeComponents.time,
      Repeat.weekly => DateTimeComponents.dayOfWeekAndTime,
    },
  );

  @override
  Future<void> cancel(int id) => _plugin.cancel(id: id);

  @override
  Future<void> cancelAll() => _plugin.cancelAll();

  @override
  Future<List<AppNotification>> scheduled() async => [
    for (final p in await _plugin.pendingNotificationRequests())
      if (p.payload case final payload?) AppNotification.fromJson(jsonDecode(payload) as Map<String, dynamic>),
  ];
}
