import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:fpdart/fpdart.dart';
import 'package:mocktail/mocktail.dart';

class Repo extends Repository {
  Repo() : super(path: 'items');

  Future<String> name(int id) => sendHttpRequest(HttpMethod.get, ':id', params: {'id': id}, decode: Decode.value);
}

class MockRepo extends Mock implements Repo {}

class Config extends AppConfig {
  @override
  final List<Connection> connections = [Http(baseUrl: 'https://api.test/')];

  @override
  final List<Global> globals = [Events(), SessionManager(), NetworkManager()];
}

void main() {
  test('start answers the requests without network and records them', () async {
    await SynapsisTest.start(Config(), () async => Synapsis.di.registerLazySingleton(Repo.new));
    SynapsisTest.respondWith('Rick');
    expect(await inject<Repo>().name(7), 'Rick');
    expect(SynapsisTest.requests.single.path, '/items/7');
    expect(inject<NetworkManager>().online, isTrue);
  });

  test('changeAddress points the connection at another server; null goes back to the config', () async {
    await SynapsisTest.start(Config(), () async => Synapsis.di.registerLazySingleton(Repo.new));
    SynapsisTest.respondWith('Rick');
    final http = Synapsis.connection<Http>('');
    await http.changeAddress('http://10.0.2.2:8430');
    await inject<Repo>().name(1);
    expect(SynapsisTest.requests.last.uri.toString(), 'http://10.0.2.2:8430/items/1');
    expect(http.address, 'http://10.0.2.2:8430');
    await http.changeAddress(null);
    await inject<Repo>().name(2);
    expect(SynapsisTest.requests.last.uri.toString(), 'https://api.test/items/2');
  });

  test("an error answer's message reaches HttpError", () async {
    await SynapsisTest.start(Config(), () async => Synapsis.di.registerLazySingleton(Repo.new));
    SynapsisTest.respondWith({'status': 409, 'message': 'email already taken'}, status: 409);
    await expectLater(
      inject<Repo>().name(1),
      throwsA(isA<HttpError>().having((e) => e.message, 'message', 'email already taken').having((e) => e.statusCode, 'status', 409)),
    );
    SynapsisTest.respondWith('no body', status: 500);
    await expectLater(inject<Repo>().name(1), throwsA(isA<HttpError>().having((e) => e.message, 'message', 'The server answered 500')));
  });

  test('NetworkManager reports the status given to start', () async {
    await SynapsisTest.start(Config(), null, NetworkStatus.offline);
    expect(inject<NetworkManager>().online, isFalse);
  });

  test('login starts a session', () async {
    await SynapsisTest.start(Config());
    await SynapsisTest.startSession('ana', roles: ['admin']);
    expect(Acl.can(roles: ['admin']), isTrue);
  });

  test('a mocktail mock replaces a class and returns async values', () async {
    await SynapsisTest.start(Config());
    final mock = MockRepo();
    SynapsisTest.replace<Repo>(mock);
    when(() => mock.name(1)).thenReturnAsync('Morty');
    expect(await inject<Repo>().name(1), 'Morty');
    verify(() => mock.name(1)).called(1);
  });

  test('Either matchers', () {
    expect(const Right<String, int>(1), isOk);
    expect(const Left<String, int>('x'), isErr);
    expect(const Right<String, int>(2), isOkWith(2));
    expect(const Left<String, int>('bad'), isErrWith(contains('ba')));
    expect(const Left<String, int>('bad'), isNot(isOk));
  });

  testWidgets('pumpScreen and tapText', (tester) async {
    var taps = 0;
    await tester.pumpScreen(
      Scaffold(
        body: TextButton(onPressed: () => taps++, child: const Text('Go')),
      ),
    );
    await tester.tapText('Go');
    expect(taps, 1);
  });

  // a splash whose progress indicator never stops: its time passes while the test waits, and it goes on to its next
  // screen inside the test's router (it used to fail with "No GoRouter found in context")
  testWidgets('pumpScreen of a splash goes on to its next screen', (tester) async {
    await tester.pumpScreen(
      const SplashScreen(
        next: Scaffold(body: Text('Users')),
        minDuration: Duration(seconds: 2),
        child: Scaffold(body: CircularProgressIndicator()),
      ),
    );
    expect(tester.takeException(), isNull);
    expect(find.text('Users'), findsOneWidget);
    await tester.closeScreen();
  });
}
