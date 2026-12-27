import 'package:fpdart/fpdart.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// The route opens that screen when the notification is tapped.
class AddReminderUseCase {
  AddReminderUseCase(this.notifications);

  final NotificationManager notifications;

  Future<Either<String, List<AppNotification>>> exec(String text, int minutes) async {
    final id = (await notifications.scheduled()).length + 1;
    final note = AppNotification(
      id: id,
      title: 'Reminder',
      body: text,
      route: '/reminder/$id',
    );
    await notifications.schedule(
      note,
      DateTime.now().add(Duration(minutes: minutes)),
    );
    return Right(await notifications.scheduled());
  }
}
