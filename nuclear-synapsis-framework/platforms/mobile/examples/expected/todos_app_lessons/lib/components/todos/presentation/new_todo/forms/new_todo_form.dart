import 'package:synapsis/synapsis.dart';

/// The form of a new todo: its fields and their rules.
class NewTodoForm {
  const NewTodoForm({required this.title});

  final String title;

  /// The rules of each field, in the order they are checked.
  static final Map<String, List<Rule>> rules = {
    'title': [
      Rules.required(),
      Rules.minLength(3),
    ],
  };

  /// The values of a new form.
  static const Map<String, Object?> initial = {
    'title': ''
,
  };

  static NewTodoForm fromValues(Map<String, Object?> v) => NewTodoForm(
        title:

v['title'] as String,
      );
}
