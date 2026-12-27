import 'package:flutter_test/flutter_test.dart';
import 'package:fpdart/fpdart.dart';
import 'package:notifications_app/components/reminders/reminders_component.dart';
import 'package:notifications_app/synapsis.g.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';
import 'package:synapsis_notifications/testing.dart';

R _resultValue<L, R>(Either<L, R> result) => (result as Right<L, R>).value;

/// Nothing reaches the device or Firebase: SynapsisTest puts both in memory, and NotificationsTest plays the user.
void main() {
  group('RemindersTest', () {
    setUp(() async {
      await SynapsisTest.start(synapsisConfig(), registerSynapsis);
    });

    test('a reminder is scheduled with the screen it opens, and is forgotten', () async {
      final items = await inject<RemindersComponent>().add('Drink water', 5);
      expect(items, isOkWith(hasLength(1)));
      expect(_resultValue(items).first.route, '/reminder/1');
      expect(await inject<RemindersComponent>().forget(1), isOkWith(isEmpty));
    });

    test('the user\'s answer decides the topic', () async {
      NotificationsTest.granted = false;
      expect(await inject<RemindersComponent>().turnOn(), isOkWith(false));
      expect(NotificationsTest.topics, isEmpty);
      NotificationsTest.granted = true;
      expect(await inject<RemindersComponent>().turnOn(), isOkWith(true));
      expect(NotificationsTest.topics, contains('news'));
    });

    test('a push that arrives with the app open is shown', () async {
      NotificationsTest.receive(AppNotification(id: 1, title: 'Sale'));
      expect(NotificationsTest.shown.first.title, 'Sale');
    });
  });
}
