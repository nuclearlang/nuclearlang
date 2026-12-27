import 'package:nuclearlang/nuclearlang.dart';

const program = r'''
Item(name: string, price: double)

items = [Item("coffee", 2.5), Item("bread", 1.2)]
for item in items
  print("${item.name}: ${item.price}")
''';

Future<void> main() async {
  final result = await runNuclear(program);
  print(result.output);
  if (result.exitCode != 0) print(result.errors);
}
