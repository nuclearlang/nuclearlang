import 'adapter.dart';

/// The push provider of a test: its token is `test-token`.
class TestPush extends PushAdapter {
  TestPush() {
    current = this;
  }

  static TestPush? current;

  late PushListener listener;
  final Set<String> topics = {};
  bool granted = true;

  @override
  bool get showsInForeground => false;

  @override
  Future<void> start(PushListener listener) async => this.listener = listener;

  @override
  Future<bool> requestPermission() async => granted;

  @override
  Future<String?> token() async => 'test-token';

  @override
  Future<void> subscribe(String topic) async => topics.add(topic);

  @override
  Future<void> unsubscribe(String topic) async => topics.remove(topic);
}
