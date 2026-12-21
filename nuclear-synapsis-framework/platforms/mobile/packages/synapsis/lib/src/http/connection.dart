import 'dart:async';
import 'dart:io' as io;

import 'package:dio/dio.dart';

import '../local/local.dart';
import 'interceptor.dart';

/// A named connection of the project config: [Http] or [WebSocket].
abstract class Connection {
  /// `connectionName`; `''` is the default connection.
  String get name;
}

/// An HTTP connection: a dio client with the options of the project config.
class Http implements Connection {
  Http({
    String connectionName = '',
    required this.baseUrl,
    this.connectTimeout,
    this.receiveTimeout,
    this.sendTimeout,
    this.headers = const {},
    this.queryParameters = const {},
    this.contentType,
    this.responseType = ResponseType.json,
    this.followRedirects = true,
    this.maxRedirects = 5,
    this.persistentConnection = true,
    this.validateStatus,
    this.interceptors = const [],
  }) : name = connectionName;

  @override
  final String name;

  /// The address of the project config.
  final String baseUrl;
  String? _address;

  /// Where the requests go: the address [changeAddress] kept on the device, else [baseUrl].
  String get address => _address ?? baseUrl;

  /// Sends the requests to [url] from now on and keeps it on the device (the next start reads it back);
  /// `null` goes back to [baseUrl]. A settings screen that lets the user point the app at their server. The kept
  /// address belongs to this [baseUrl]: when the project config gives another one (a new `env`), it is forgotten.
  Future<void> changeAddress(String? url) async {
    _address = url == null || url.isEmpty ? null : url;
    dio.options.baseUrl = _slashed(address);
    if (Local.memory) return;
    final a = _address;
    a == null ? await Local.storage.delete(key: _storageKey) : await Local.storage.write(key: _storageKey, value: a);
  }

  /// Reads the address [changeAddress] kept ([Synapsis.start] does it for every connection).
  Future<void> restoreAddress() async {
    if (Local.memory) return;
    // a device without a secure storage (a Linux desktop without libsecret) starts with the config's address
    final kept = await Local.storage.read(key: _storageKey).catchError((Object _) => null);
    if (kept == null || kept.isEmpty) return;
    _address = kept;
    dio.options.baseUrl = _slashed(kept);
  }

  // the config's address is part of the key: an address kept while the config said another one (a backend that
  // moved to another port, another build of an app with the same name on this device) never overrides the new one
  String get _storageKey => 'synapsis.http.$name.address@$baseUrl';

  // dio joins the base and a relative path as text: without a final `/`, `https://host` + `todos` would be the
  // host `hosttodos`
  static String _slashed(String url) => url.isEmpty || url.endsWith('/') ? url : '$url/';

  final Duration? connectTimeout;
  final Duration? receiveTimeout;
  final Duration? sendTimeout;
  final Map<String, String> headers;
  final Map<String, Object?> queryParameters;

  /// Content type of the requests with a body. By default dio's: JSON for maps and lists. Never a default for
  /// every request: a GET with `Content-Type` makes the browser send a CORS preflight first (and dio warns).
  final String? contentType;
  final ResponseType responseType;
  final bool followRedirects;
  final int maxRedirects;
  final bool persistentConnection;
  final bool Function(int? status)? validateStatus;
  final List<HttpInterceptor> interceptors;

  /// The dio client, created the first time it is used. Tests can replace it.
  late Dio dio = _build();

  Dio _build() {
    final d = Dio(
      BaseOptions(
        baseUrl: _slashed(address),
        connectTimeout: connectTimeout,
        receiveTimeout: receiveTimeout,
        sendTimeout: sendTimeout,
        headers: headers,
        queryParameters: queryParameters,
        contentType: contentType,
        responseType: responseType,
        followRedirects: followRedirects,
        maxRedirects: maxRedirects,
        persistentConnection: persistentConnection,
        validateStatus: validateStatus,
      ),
    );
    d.interceptors.addAll(interceptors.map(DioInterceptorAdapter.new));
    return d;
  }
}

/// A WebSocket connection of the project config. Use `wss://` outside development: `ws://` is not
/// encrypted.
class WebSocket implements Connection {
  WebSocket({
    String connectionName = '',
    required this.uri,
    this.headers = const {},
    this.protocols,
    this.pingInterval,
    this.interceptors = const [],
  }) : name = connectionName;

  @override
  final String name;
  final String uri;
  final Map<String, String> headers;
  final List<String>? protocols;
  final Duration? pingInterval;

  /// Called with each message before it is delivered (decode, log, filter).
  final List<Object? Function(Object? message)> interceptors;

  io.WebSocket? _socket;

  /// Opens the socket (once) and returns its messages, after the interceptors.
  Future<Stream<Object?>> connect() async {
    final s = _socket ??= await io.WebSocket.connect(uri, headers: headers, protocols: protocols);
    s.pingInterval = pingInterval;
    return s.map((m) => interceptors.fold<Object?>(m, (value, f) => f(value)));
  }

  void send(Object? message) {
    final s = _socket;
    if (s == null) throw StateError('WebSocket "$name" is not connected; call connect() first');
    s.add(message);
  }

  Future<void> close() async {
    await _socket?.close();
    _socket = null;
  }
}
