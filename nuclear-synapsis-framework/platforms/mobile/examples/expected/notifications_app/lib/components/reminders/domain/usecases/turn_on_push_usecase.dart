import 'package:fpdart/fpdart.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// Asked when the user can see why, never when the app starts. The provider may not answer (no network).
class TurnOnPushUseCase {
  TurnOnPushUseCase(this.notifications);

  final NotificationManager notifications;

  Future<Either<String, bool>> exec() async {
    final granted = await notifications.requestPermission();
    try {
      if (granted) {
        await notifications.subscribe('news');
      }
      return Right(granted);
    } catch (error) {
      Log.w(
        'the push provider did not answer: $error',
        at: 'reminders › usecase › TurnOnPushUseCase.exec · components/reminders/domain/usecases/turn_on_push_usecase.nuc:12',
      );
      return Left('The news could not be turned on: try again later');
    }
  }
}
