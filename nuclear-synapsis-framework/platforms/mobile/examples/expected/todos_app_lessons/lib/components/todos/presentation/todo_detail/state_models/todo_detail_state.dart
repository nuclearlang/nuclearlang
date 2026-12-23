import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

/// The states of the detail screen: each field is one.
enum TodoDetailStateStatus { initial, full, error, loading }

class TodoDetailState {
  const TodoDetailState._({required this.status, this.full, this.error});

  const TodoDetailState.initial() : this._(status: TodoDetailStateStatus.initial);
  const TodoDetailState.full(Todo full) : this._(status: TodoDetailStateStatus.full, full: full);
  const TodoDetailState.error(TodoError error) : this._(status: TodoDetailStateStatus.error, error: error);
  const TodoDetailState.loading() : this._(status: TodoDetailStateStatus.loading);

  final TodoDetailStateStatus status;
  final Todo? full;
  final TodoError? error;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is TodoDetailState &&
          status == other.status &&
          full == other.full &&
          error == other.error;

  @override
  int get hashCode => Object.hash(status, Object.hashAll([full, error, ]));

  @override
  String toString() => 'TodoDetailState.${status.name}';
}

/// One widget for each state of [TodoDetailState]; a state without a builder shows [orElse].
class TodoDetailStateBuilder<M extends StateStreamable<TodoDetailState>> extends StatelessWidget {
  const TodoDetailStateBuilder({super.key, this.initial, this.full, this.error, this.loading, this.orElse});

  final Widget Function()? initial;
  final Widget Function(Todo full)? full;
  final Widget Function(TodoError error)? error;
  final Widget Function()? loading;
  final Widget Function()? orElse;

  @override
  Widget build(BuildContext context) => BlocBuilder<M, TodoDetailState>(
        builder: (context, state) =>
            switch (state.status) {
              TodoDetailStateStatus.initial => initial?.call(),
              TodoDetailStateStatus.full => full?.call(state.full!),
              TodoDetailStateStatus.error => error?.call(state.error!),
              TodoDetailStateStatus.loading => loading?.call(),
            } ??
            orElse?.call() ??
            const SizedBox.shrink(),
      );
}
