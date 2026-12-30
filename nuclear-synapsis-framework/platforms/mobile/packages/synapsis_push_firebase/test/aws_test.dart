import 'package:flutter_test/flutter_test.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:synapsis_push_firebase/synapsis_push_firebase.dart';

class Aws extends AwsPush {
  Aws({super.automatic});

  String? given = 'abc';

  @override
  Future<String?> token() async => given;
}

class Config extends AppConfig {
  @override
  List<Connection> get connections => [Http(baseUrl: 'http://localhost/api')];
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUp(() => SynapsisTest.start(Config()));
  tearDown(SynapsisTest.reset);

  test('the device is registered in the backend, never in AWS', () async {
    SynapsisTest.respondWith({});
    final aws = Aws();
    await aws.register();
    await aws.register('changed');
    expect(SynapsisTest.requests.map((r) => '$r ${r.body}'), [
      'POST http://localhost/api/push/devices {token: abc, platform: android}',
      'POST http://localhost/api/push/devices {token: changed, platform: android}',
    ]);
  });

  test('a route that asks for more than the token gets it in the URL', () async {
    SynapsisTest.respondWith({});
    await Aws(automatic: false).register(null, {'session': 's1'});
    expect(SynapsisTest.requests.single.toString(), contains('push/devices?session=s1'));
  });

  test('a topic is asked of the backend with the token', () async {
    SynapsisTest.respondWith({});
    await Aws().subscribe('a/b');
    await Aws().unsubscribe('news');
    expect(SynapsisTest.requests.map((r) => '${r.method} ${r.path}'), [
      'POST /api/push/devices/topics/a%2Fb',
      'DELETE /api/push/devices/topics/news',
    ]);
  });

  test('a backend that fails, or a device with no token yet, does not stop the app', () async {
    SynapsisTest.respondWith({'message': 'no'}, status: 500);
    await Aws().register();
    await (Aws()..given = null).register();
    expect(SynapsisTest.requests, hasLength(1));
    await expectLater((Aws()..given = null).subscribe('x'), throwsStateError);
  });
}
