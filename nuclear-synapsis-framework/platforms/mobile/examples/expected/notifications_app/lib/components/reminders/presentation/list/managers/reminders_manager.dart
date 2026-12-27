import 'package:fpdart/fpdart.dart';
import 'package:notifications_app/components/reminders/presentation/list/state_models/reminders_state.dart';
import 'package:notifications_app/components/reminders/reminders_component.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

class RemindersManager extends StateManager<RemindersState> {
  RemindersManager(this.reminders) : super(const RemindersState.initial()) {
    load();
  }

  final RemindersComponent reminders;

  void loading() => emit(RemindersState.loading());

  Future<void> load() async {
    loading();
    final turn$ = stateTurn();
    final result = await _load();
    if (!isLatestTurn(turn$)) return;
    emit(result.match(RemindersState.error, RemindersState.loaded));
  }

  Future<Either<String, List<AppNotification>>> _load() async {
    return await reminders.pending();
  }

  Future<void> add(String text) async {
    final turn$ = stateTurn();
    final result = await _add(text);
    if (!isLatestTurn(turn$)) return;
    emit(result.match(RemindersState.error, RemindersState.loaded));
  }

  Future<Either<String, List<AppNotification>>> _add(String text) async {
    return await reminders.add(text, 1);
  }

  Future<void> forget(int id) async {
    final turn$ = stateTurn();
    final result = await _forget(id);
    if (!isLatestTurn(turn$)) return;
    emit(result.match(RemindersState.error, RemindersState.loaded));
  }

  Future<Either<String, List<AppNotification>>> _forget(int id) async {
    return await reminders.forget(id);
  }

  Future<void> turnOn() async {
    final turn$ = stateTurn();
    final result = await _turnOn();
    if (!isLatestTurn(turn$)) return;
    emit(result.match(RemindersState.error, RemindersState.loaded));
  }

  Future<Either<String, List<AppNotification>>> _turnOn() async {
    final turnOnResult = await reminders.turnOn();
    if (turnOnResult case Left(:final value)) return Left(value);
    return await reminders.pending();
  }
}
