import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:synapsis_notifications/src/local.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';
import 'package:synapsis_notifications/testing.dart';

class FakePush extends PushAdapter {
  FakePush({this.fails = false, this.foreground = false});

  final bool fails;
  final bool foreground;
  late PushListener listener;
  final topics = <String>{};
  bool stopped = false;

  @override
  bool get showsInForeground => foreground;

  @override
  Future<void> start(PushListener l) async {
    listener = l;
    if (fails) throw StateError('no Google services');
  }

  @override
  Future<bool> requestPermission() async => false;

  @override
  Future<String?> token() async => 'abc';

  @override
  Future<void> subscribe(String topic) async => topics.add(topic);

  @override
  Future<void> unsubscribe(String topic) async => topics.remove(topic);

  @override
  Future<void> stop() async => stopped = true;
}

class Config extends AppConfig {
  Config(this.manager, [this.push]);

  final NotificationManager manager;
  final PushAdapter? push;

  @override
  List<Connection> get connections => [Http(baseUrl: 'http://localhost/'), ?push];

  @override
  List<Global> get globals => [manager];
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late MemoryNotifications local;
  setUp(() {
    Local.memory = true;
    local = MemoryNotifications();
  });
  tearDown(() async {
    NotificationManager.openRoute = null;
    await Synapsis.reset();
  });

  Future<NotificationManager> start([PushAdapter? push]) async {
    await Synapsis.start(Config(NotificationManager(local: local), push));
    return inject<NotificationManager>();
  }

  test('without a provider: local ones, and a clear error for what needs it', () async {
    final n = await start();
    await n.show(const AppNotification(id: 1, title: 'Hi'));
    await n.schedule(const AppNotification(id: 2, title: 'Later'), DateTime.now().add(const Duration(hours: 1)));
    expect(local.shown[1]!.title, 'Hi');
    expect((await n.scheduled()).single.id, 2);
    await n.cancel(2);
    expect(await n.scheduled(), isEmpty);
    expect(() => n.schedule(const AppNotification(), DateTime(2020)), throwsArgumentError);
    expect(await n.requestPermission(), isTrue);
    await expectLater(n.token(), throwsStateError);
  });

  test('a push is an event, and is shown when the provider does not', () async {
    final push = FakePush();
    final n = await start(push);
    final seen = <AppNotification>[];
    Events.subscribe<NotificationReceived>((e) => seen.add(e.notification));
    push.listener.received(AppNotification.push(id: 'm1', title: 'Order', data: {'route': '/orders/7', 'n': 3}));
    push.listener.received(AppNotification.push(id: 'm2', data: {'sync': true}));
    expect(seen.map((s) => s.data), [
      {'route': '/orders/7', 'n': '3'},
      {'sync': 'true'},
    ]);
    expect(local.shown.values.map((s) => s.title), ['Order'], reason: 'one with no text is not shown');
    expect(await n.token(), 'abc');
    await n.subscribe('news');
    expect(push.topics, {'news'});
    expect(await n.requestPermission(), isFalse);
    await Synapsis.reset();
    expect(push.stopped, isTrue);
  });

  test('one the provider shows is not shown twice', () async {
    final push = FakePush(foreground: true);
    await start(push);
    push.listener.received(const AppNotification(title: 'Order'));
    expect(local.shown, isEmpty);
  });

  testWidgets('a tap opens the route after the first frame, and only one of the app', (tester) async {
    final routes = <String>[];
    NotificationManager.openRoute = routes.add;
    await start();
    final opened = <int>[];
    Events.subscribe<NotificationOpened>((e) => opened.add(e.notification.id));
    local.tap(const AppNotification(id: 1, route: '/orders/7'));
    local.tap(const AppNotification(id: 1, route: '/orders/7'));
    expect(routes, isEmpty);
    await tester.pumpWidget(const SizedBox());
    local.tap(const AppNotification(id: 2, route: 'https://example.com'));
    local.tap(const AppNotification(id: 3, route: '//example.com'));
    await tester.pump();
    expect(routes, ['/orders/7']);
    expect(opened, [1, 2, 3]);
  });

  test('a provider that does not start leaves the app working', () async {
    final n = await start(FakePush(fails: true));
    await n.show(const AppNotification(id: 1, title: 'Hi'));
    expect(local.shown, hasLength(1));
  });

  test('SynapsisTest.start needs no device', () async {
    await SynapsisTest.start(Config(NotificationManager(), FakePush()));
    final n = inject<NotificationManager>();
    await n.show(const AppNotification(id: 1, title: 'Hi'));
    NotificationsTest.receive(const AppNotification(id: 2, title: 'Order'));
    expect(NotificationsTest.shown.map((s) => s.title), ['Hi', 'Order']);
    expect(await n.token(), 'test-token');
    await n.subscribe('news');
    expect(NotificationsTest.topics, {'news'});
  });

  test('a notification goes and comes back as JSON', () {
    const n = AppNotification(id: 3, title: 'a', body: 'b', route: '/x', data: {'k': 'v'});
    expect(AppNotification.fromJson(n.toJson()).toJson(), n.toJson());
  });
}
