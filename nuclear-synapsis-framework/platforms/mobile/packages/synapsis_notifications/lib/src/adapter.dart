import 'package:synapsis/synapsis.dart';

import 'notification.dart';

/// Where an adapter tells what its provider's SDK received.
abstract interface class PushListener {
  void received(AppNotification notification);

  void opened(AppNotification notification);

  void tokenChanged(String token);
}

/// A push provider: a connection of the project config, as the app's `Http`. `NotificationManager` starts it. Any
/// provider is added by extending this class; the app's code does not change with the provider.
abstract class PushAdapter implements Connection {
  PushAdapter({String connectionName = 'push'}) : name = connectionName;

  @override
  final String name;

  /// Whether the provider itself shows a push that arrives with the app open; otherwise `NotificationManager` does.
  bool get showsInForeground => true;

  /// Starts the SDK and tells [listener] what arrives. It does not ask for the permission.
  Future<void> start(PushListener listener);

  /// Asks the user for the permission to notify; whether it is granted.
  Future<bool> requestPermission();

  /// The token of this device, null while the provider has not given one.
  Future<String?> token();

  /// Receives what is sent to [topic] (the provider's topic or tag).
  Future<void> subscribe(String topic);

  Future<void> unsubscribe(String topic);

  Future<void> stop() async {}
}
