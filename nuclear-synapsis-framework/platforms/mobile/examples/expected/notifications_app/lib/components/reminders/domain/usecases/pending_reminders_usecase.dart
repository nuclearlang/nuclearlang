import 'package:fpdart/fpdart.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

class PendingRemindersUseCase {
  PendingRemindersUseCase(this.notifications);

  final NotificationManager notifications;

  Future<Either<String, List<AppNotification>>> exec() async {
    return Right(await notifications.scheduled());
  }
}
