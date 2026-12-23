import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

/// The states of the screen: the form until it is sent, then the todo the API answered.
enum NewTodoStateStatus { initial, done, error, loading }

class NewTodoState {
  const NewTodoState._({required this.status, this.done, this.error});

  const NewTodoState.initial() : this._(status: NewTodoStateStatus.initial);
  const NewTodoState.done(Todo done) : this._(status: NewTodoStateStatus.done, done: done);
  const NewTodoState.error(TodoError error) : this._(status: NewTodoStateStatus.error, error: error);
  const NewTodoState.loading() : this._(status: NewTodoStateStatus.loading);

  final NewTodoStateStatus status;
  final Todo? done;
  final TodoError? error;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is NewTodoState &&
          status == other.status &&
          done == other.done &&
          error == other.error;

  @override
  int get hashCode => Object.hash(status, Object.hashAll([done, error, ]));

  @override
  String toString() => 'NewTodoState.${status.name}';
}

/// One widget for each state of [NewTodoState]; a state without a builder shows [orElse].
class NewTodoStateBuilder<M extends StateStreamable<NewTodoState>> extends StatelessWidget {
  const NewTodoStateBuilder({super.key, this.initial, this.done, this.error, this.loading, this.orElse});

  final Widget Function()? initial;
  final Widget Function(Todo done)? done;
  final Widget Function(TodoError error)? error;
  final Widget Function()? loading;
  final Widget Function()? orElse;

  @override
  Widget build(BuildContext context) => BlocBuilder<M, NewTodoState>(
        builder: (context, state) =>
            switch (state.status) {
              NewTodoStateStatus.initial => initial?.call(),
              NewTodoStateStatus.done => done?.call(state.done!),
              NewTodoStateStatus.error => error?.call(state.error!),
              NewTodoStateStatus.loading => loading?.call(),
            } ??
            orElse?.call() ??
            const SizedBox.shrink(),
      );
}
