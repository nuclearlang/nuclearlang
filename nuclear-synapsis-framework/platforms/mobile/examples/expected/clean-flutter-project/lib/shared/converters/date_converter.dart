import 'package:json_annotation/json_annotation.dart';

DateTime? _parseDate(String text) {
  final m = RegExp(r'^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d+))?)?(Z|[+-]\d\d:?\d\d)?)?$').firstMatch(text);
  if (m == null) return null;
  int part(int i) => int.parse(m[i] ?? '0');
  final ms = int.parse((m[7] ?? '').padRight(3, '0').substring(0, 3));
  if (part(4) > 23 || part(5) > 59 || part(6) > 59) return null;
  final zone = m[8];
  final date = zone == null
      ? DateTime(part(1), part(2), part(3), part(4), part(5), part(6), ms)
      : DateTime.utc(part(1), part(2), part(3), part(4), part(5), part(6), ms);
  // a day the month does not have rolls over into the next month: it is not a date
  if (date.month != part(2) || date.day != part(3)) return null;
  if (zone == null || zone == 'Z') return date;
  final offset = Duration(hours: int.parse(zone.substring(1, 3)), minutes: int.parse(zone.substring(zone.length - 2)));
  return zone[0] == '-' ? date.add(offset) : date.subtract(offset);
}

/// The API sends dates as ISO 8601 text ("2017-11-10T12:56:33.798Z").
class DateConverter implements JsonConverter<DateTime, String> {
  const DateConverter();

  @override
  DateTime fromJson(String json) {
    return _parseDate(json)!;
  }

  @override
  String toJson(DateTime value) {
    return DateTime.fromMillisecondsSinceEpoch(value.millisecondsSinceEpoch, isUtc: true).toIso8601String();
  }
}
