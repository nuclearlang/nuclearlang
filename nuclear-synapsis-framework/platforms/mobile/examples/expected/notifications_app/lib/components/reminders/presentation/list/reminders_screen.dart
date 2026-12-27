import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:notifications_app/components/reminders/presentation/list/managers/reminders_manager.dart';
import 'package:notifications_app/components/reminders/presentation/list/state_models/reminders_state.dart';
import 'package:synapsis/synapsis.dart';

class RemindersScreen extends StatelessWidget {
  const RemindersScreen({super.key});

  @override
  Widget build(BuildContext context) => MultiBlocProvider(
        providers: [
          BlocProvider<RemindersManager>(create: (_) => inject<RemindersManager>()),
        ],
        child: _RemindersScreenView(),
      );
}

class _RemindersScreenView extends StatelessWidget {
  const _RemindersScreenView();

  @override
  Widget build(BuildContext context) {
    final manager = context.read<RemindersManager>();
    return Scaffold(
      appBar: AppBar(
        title: Text('Reminders'),
        actions: [TextButton(onPressed: () => manager.turnOn(), child: Text('Notify me'))],
      ),
      floatingActionButton: FloatingActionButton(
        tooltip: 'Add a reminder',
        onPressed: () => manager.add('Drink water'),
        child: Icon(Icons.add),
      ),
      body: RemindersStateBuilder<RemindersManager>(
        loading: () => Center(child: CircularProgressIndicator()),
        loaded: (items) => ListView(children: items.map((n) => ListTile(title: Text(n.body), onTap: () => manager.forget(n.id))).toList()),
        error: (e) => Center(child: Text(e)),
      ),
    );
  }
}
