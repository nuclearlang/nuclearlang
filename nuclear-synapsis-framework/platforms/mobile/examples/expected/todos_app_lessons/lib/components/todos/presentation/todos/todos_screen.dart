import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/presentation/new_todo/new_todo_screen.dart';
import 'package:todos_app/components/todos/presentation/todo_detail/todo_detail_screen.dart';
import 'package:todos_app/components/todos/presentation/todos/managers/todos_manager.dart';
import 'package:todos_app/components/todos/presentation/todos/state_models/todos_state.dart';

/// The todos, as a list.
class TodosScreen extends StatelessWidget {
  const TodosScreen({super.key});

  @override
  Widget build(BuildContext context) => MultiBlocProvider(
        providers: [
          BlocProvider<TodosManager>(create: (_) => inject<TodosManager>()),
        ],
        child: _TodosScreenView(),
      );
}

class _TodosScreenView extends StatelessWidget {
  const _TodosScreenView();

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text('Todos'),
        actions: [
          TextButton(
            onPressed: () => context.read<TodosManager>().showOpen(),
            child: Text('Only open'),
          ),
        ],
      ),
      body: TodosStateBuilder<TodosManager>(
        loading: () => Center(child: CircularProgressIndicator()),
        full: (items) => ListView.builder(
          itemCount: items.length,
          itemBuilder: (context, index) => ListTile(
            title: Text(items[index].title),
            onTap: () => context.pushTo(TodoDetailScreen(id: items[index].id)),
          ),
        ),
        error: (e) => Center(child: Text(e.message)),
      ),
      floatingActionButton: FloatingActionButton(
        onPressed: () => context.pushTo(NewTodoScreen()),
        child: Icon(Icons.add),
      ),
    );
  }
}
