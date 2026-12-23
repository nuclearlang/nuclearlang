import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/presentation/todo_detail/managers/todo_detail_manager.dart';
import 'package:todos_app/components/todos/presentation/todo_detail/state_models/todo_detail_state.dart';

/// One todo, at its own address.
class TodoDetailScreen extends StatelessWidget {
  const TodoDetailScreen({super.key, required this.id});

  final int id;

  @override
  Widget build(BuildContext context) => MultiBlocProvider(
        providers: [
          BlocProvider<TodoDetailManager>(create: (_) => inject<TodoDetailManager>()),
        ],
        child: _TodoDetailScreenView(id: id),
      );
}

class _TodoDetailScreenView extends StatefulWidget {
  const _TodoDetailScreenView({required this.id});

  final int id;

  @override
  State<_TodoDetailScreenView> createState() => _TodoDetailScreenState();
}

class _TodoDetailScreenState extends State<_TodoDetailScreenView> {
  @override
  void initState() {
    super.initState();
    context.read<TodoDetailManager>().load(widget.id);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text('Todo ${widget.id}')),
      body: TodoDetailStateBuilder<TodoDetailManager>(
        loading: () => Center(child: CircularProgressIndicator()),
        full: (todo) => ListTile(
          title: Text(todo.title),
          subtitle: Text(todo.completed ? 'Completed' : 'Open'),
        ),
        error: (e) => Center(child: Text(e.message)),
      ),
    );
  }
}
