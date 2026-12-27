import 'package:fpdart/fpdart.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

class ForgetReminderUseCase {
  ForgetReminderUseCase(this.notifications);

  final NotificationManager notifications;

  Future<Either<String, List<AppNotification>>> exec(int id) async {
    await notifications.cancel(id);
    return Right(await notifications.scheduled());
  }
}
