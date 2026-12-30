import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

import 'firebase.dart';

/// Push through Amazon SNS. SNS delivers through Firebase, so the app gets a Firebase token and gives it to its
/// backend, which holds the AWS credentials and creates the SNS endpoint; the app never has them.
///
/// `POST <path>` `{token, platform}` registers the device: when the app starts, when its token changes and when a
/// session starts; with [automatic] false only when the app calls [register], where its route asks for more than the
/// token or only takes devices of a session. `POST` / `DELETE <path>/topics/<topic>` `{token}` subscribes it to an SNS topic.
class AwsPush extends FirebasePush {
  AwsPush({super.connectionName, this.connection = '', this.path = 'push/devices', this.automatic = true});

  /// The `Http` connection of the backend (its `connectionName`).
  final String connection;
  final String path;

  /// Registers the device by itself. False: the app does it, with [register].
  final bool automatic;

  Subscription? _session;

  Http get _http => Synapsis.connection<Http>(connection);

  @override
  Future<void> start(PushListener listener) async {
    if (!automatic) return super.start(listener);
    await super.start(_Registering(listener, register));
    // a backend may take devices only from its users
    _session = Events.subscribe<SessionStarted<Object?>>((_) => unawaited(register()));
    unawaited(register());
  }

  /// Gives the backend the token of this device ([changed]: the one it just got); [query] goes in the URL, for a route
  /// that asks for more. A failure is logged, and the next start tries again.
  Future<void> register([String? changed, Map<String, Object?> query = const {}]) async {
    try {
      final value = changed ?? await token();
      if (value == null) return;
      await _http.dio.post<Object?>(
        path,
        data: {'token': value, 'platform': defaultTargetPlatform.name.toLowerCase()},
        queryParameters: query.isEmpty ? null : query,
      );
    } catch (e) {
      Log.w('the backend did not register the push token of this device: $e');
    }
  }

  Future<Map<String, String>> _body() async =>
      {'token': await token() ?? (throw StateError('this device has no push token yet'))};

  String _topic(String topic) => '$path/topics/${Uri.encodeComponent(topic)}';

  @override
  Future<void> subscribe(String topic) async => _http.dio.post<Object?>(_topic(topic), data: await _body());

  @override
  Future<void> unsubscribe(String topic) async => _http.dio.delete<Object?>(_topic(topic), data: await _body());

  @override
  Future<void> stop() async {
    _session?.cancel();
    await super.stop();
  }
}

class _Registering implements PushListener {
  _Registering(this._next, this._register);

  final PushListener _next;
  final Future<void> Function(String token) _register;

  @override
  void received(AppNotification notification) => _next.received(notification);

  @override
  void opened(AppNotification notification) => _next.opened(notification);

  @override
  void tokenChanged(String token) {
    unawaited(_register(token));
    _next.tokenChanged(token);
  }
}
