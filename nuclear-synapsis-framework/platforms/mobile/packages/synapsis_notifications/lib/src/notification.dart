import 'dart:convert';

/// What a notification says and carries, the same for a local one and for a push of any provider.
class AppNotification {
  const AppNotification({this.id = 0, this.title = '', this.body = '', this.route, this.data = const {}});

  /// Reads back [toJson].
  factory AppNotification.fromJson(Map<String, dynamic> json) => AppNotification(
    id: json['id'] as int? ?? 0,
    title: json['title'] as String? ?? '',
    body: json['body'] as String? ?? '',
    route: json['route'] as String?,
    data: textData(json['data'] as Map?),
  );

  /// A push as its provider gives it: its `route` is the key `route` of its [data].
  factory AppNotification.push({Object? id, String? title, String? body, Map<Object?, Object?>? data}) {
    final values = textData(data);
    return AppNotification(
      id: id is int ? id : '${id ?? '$title$body$values'}'.hashCode & 0x7fffffff,
      title: title ?? '',
      body: body ?? '',
      route: values['route'],
      data: values,
    );
  }

  /// Showing or scheduling another one with the same id replaces it.
  final int id;
  final String title;
  final String body;

  /// The screen it opens when it is tapped, by its URL (`/orders/7`).
  final String? route;
  final Map<String, String> data;

  Map<String, dynamic> toJson() => {'id': id, 'title': title, 'body': body, 'route': ?route, 'data': data};

  /// [data] with texts only: a value that is not a text is written as JSON.
  static Map<String, String> textData(Map<Object?, Object?>? data) => {
    for (final MapEntry(:key, :value) in (data ?? const {}).entries)
      if (value != null) '$key': value is String ? value : jsonEncode(value),
  };
}
