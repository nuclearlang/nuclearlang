import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

enum RemindersStateStatus { initial, loaded, loading, error }

class RemindersState {
  const RemindersState._({required this.status, this.loaded, this.error});

  const RemindersState.initial() : this._(status: RemindersStateStatus.initial);
  const RemindersState.loaded(List<AppNotification> loaded) : this._(status: RemindersStateStatus.loaded, loaded: loaded);
  const RemindersState.loading() : this._(status: RemindersStateStatus.loading);
  const RemindersState.error(String error) : this._(status: RemindersStateStatus.error, error: error);

  final RemindersStateStatus status;
  final List<AppNotification>? loaded;
  final String? error;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is RemindersState &&
          status == other.status &&
          listEquals(loaded, other.loaded) &&
          error == other.error;

  @override
  int get hashCode => Object.hash(status, Object.hashAll([Object.hashAll(loaded ?? const []), error, ]));

  @override
  String toString() => 'RemindersState.${status.name}';
}

/// One widget for each state of [RemindersState]; a state without a builder shows [orElse].
class RemindersStateBuilder<M extends StateStreamable<RemindersState>> extends StatelessWidget {
  const RemindersStateBuilder({super.key, this.initial, this.loaded, this.loading, this.error, this.orElse});

  final Widget Function()? initial;
  final Widget Function(List<AppNotification> loaded)? loaded;
  final Widget Function()? loading;
  final Widget Function(String error)? error;
  final Widget Function()? orElse;

  @override
  Widget build(BuildContext context) => BlocBuilder<M, RemindersState>(
        builder: (context, state) =>
            switch (state.status) {
              RemindersStateStatus.initial => initial?.call(),
              RemindersStateStatus.loaded => loaded?.call(state.loaded!),
              RemindersStateStatus.loading => loading?.call(),
              RemindersStateStatus.error => error?.call(state.error!),
            } ??
            orElse?.call() ??
            const SizedBox.shrink(),
      );
}
