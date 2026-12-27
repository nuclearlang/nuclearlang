import 'package:fpdart/fpdart.dart';
import 'package:notifications_app/components/reminders/domain/usecases/add_reminder_usecase.dart';
import 'package:notifications_app/components/reminders/domain/usecases/forget_reminder_usecase.dart';
import 'package:notifications_app/components/reminders/domain/usecases/pending_reminders_usecase.dart';
import 'package:notifications_app/components/reminders/domain/usecases/turn_on_push_usecase.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

class RemindersComponent {
  Future<Either<String, List<AppNotification>>> pending() async {
    return await inject<PendingRemindersUseCase>().exec();
  }

  Future<Either<String, List<AppNotification>>> add(String text, int minutes) async {
    return await inject<AddReminderUseCase>().exec(text, minutes);
  }

  Future<Either<String, List<AppNotification>>> forget(int id) async {
    return await inject<ForgetReminderUseCase>().exec(id);
  }

  Future<Either<String, bool>> turnOn() async {
    return await inject<TurnOnPushUseCase>().exec();
  }
}
