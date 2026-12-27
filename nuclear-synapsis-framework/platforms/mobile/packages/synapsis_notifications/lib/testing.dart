/// Test helpers of the `notifications` plugin: with `SynapsisTest.start` nothing reaches the device or a provider.
library;

import 'src/local.dart';
import 'src/notification.dart';
import 'src/push_test.dart';

/// What the app notified in a test, and what a provider or the user would do.
abstract final class NotificationsTest {
  static MemoryNotifications get _local =>
      MemoryNotifications.current ??
      (throw StateError('call SynapsisTest.start with a project config that has NotificationManager() in its globals'));

  /// The notifications shown and not cancelled.
  static List<AppNotification> get shown => _local.shown.values.toList();

  /// The topics the app is subscribed to.
  static Set<String> get topics => TestPush.current!.topics;

  /// Whether the user gives the permission.
  static set granted(bool value) => _local.granted = TestPush.current!.granted = value;

  /// A push arrives with the app open.
  static void receive(AppNotification notification) => TestPush.current!.listener.received(notification);

  /// The user taps [notification]. Then pump a frame.
  static void tap(AppNotification notification) => _local.tap(notification);
}
