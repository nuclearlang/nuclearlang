import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/presentation/new_todo/managers/new_todo_form_manager.dart';
import 'package:todos_app/components/todos/presentation/new_todo/managers/new_todo_manager.dart';
import 'package:todos_app/components/todos/presentation/new_todo/state_models/new_todo_state.dart';

/// A form for one todo: SynapsisForm binds each field to NewTodoForm by its name.
class NewTodoScreen extends StatelessWidget {
  const NewTodoScreen({super.key});

  @override
  Widget build(BuildContext context) => MultiBlocProvider(
        providers: [
          BlocProvider<NewTodoManager>(create: (_) => inject<NewTodoManager>()),
          BlocProvider<NewTodoFormManager>(create: (_) => inject<NewTodoFormManager>()),
        ],
        child: _NewTodoScreenView(),
      );
}

class _NewTodoScreenView extends StatelessWidget {
  const _NewTodoScreenView();

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text('New todo')),
      body: NewTodoStateBuilder<NewTodoManager>(
        initial: () => Padding(
          padding: EdgeInsets.all(24),
          child: SynapsisForm(
            manager: context.read<NewTodoFormManager>(),
            onSubmit: (form) => context.read<NewTodoManager>().add(form),
            child: Column(
              children: [
                FormTextField('title', label: 'Title'),
                SizedBox(height: 24),
                FormSubmit(child: Text('Add')),
              ],
            ),
          ),
        ),
        loading: () => Center(child: CircularProgressIndicator()),
        done: (todo) => Center(child: Text('Added: ${todo.title}')),
        error: (e) => Center(child: Text(e.message)),
      ),
    );
  }
}
