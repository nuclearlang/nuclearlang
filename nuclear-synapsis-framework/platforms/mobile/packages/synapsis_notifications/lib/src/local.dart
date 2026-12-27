import 'manager.dart';
import 'notification.dart';

/// Who shows the local notifications: the device, or the memory in a test.
abstract interface class LocalNotifications {
  Future<void> start(void Function(AppNotification notification) opened);

  Future<bool> requestPermission();

  Future<void> show(AppNotification notification);

  Future<void> schedule(AppNotification notification, DateTime at, Repeat repeat);

  Future<void> cancel(int id);

  Future<void> cancelAll();

  Future<List<AppNotification>> scheduled();
}

/// Local notifications of a test: nothing reaches the device.
class MemoryNotifications implements LocalNotifications {
  MemoryNotifications() {
    current = this;
  }

  static MemoryNotifications? current;

  final Map<int, AppNotification> shown = {};
  final Map<int, AppNotification> pending = {};
  bool granted = true;

  /// Taps a notification, as the user does.
  late void Function(AppNotification notification) tap;

  @override
  Future<void> start(void Function(AppNotification notification) opened) async => tap = opened;

  @override
  Future<bool> requestPermission() async => granted;

  @override
  Future<void> show(AppNotification n) async => shown[n.id] = n;

  @override
  Future<void> schedule(AppNotification n, DateTime at, Repeat repeat) async => pending[n.id] = n;

  @override
  Future<void> cancel(int id) async {
    shown.remove(id);
    pending.remove(id);
  }

  @override
  Future<void> cancelAll() async {
    shown.clear();
    pending.clear();
  }

  @override
  Future<List<AppNotification>> scheduled() async => pending.values.toList();
}
