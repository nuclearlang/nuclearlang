# nuclearlang

Run [NuclearLang](https://nuclearlang.github.io) programs from Dart or from a terminal, with nothing else to install.
NuclearLang is a minimal language, easy to read and to write for people and AI agents, that becomes TypeScript, Dart
and Python.

**[Website](https://nuclearlang.github.io)** ·
**[Guide](https://nuclearlang.github.io/nuclearlang/guide/README)** ·
**[Repository](https://github.com/nuclearlang/nuclearlang)** ·
**[Issues](https://github.com/nuclearlang/nuclearlang/issues)** ·
**[synapsis, its runtime for Flutter](https://pub.dev/packages/synapsis)**

## In a terminal

```sh
dart pub global activate nuclearlang
nuclearlang hello.nuc     # run a file
nuclearlang               # the interactive console
```

`hello.nuc`:

```text
names = ["Ana", "Leo"]
for name in names
  print("Hi ${name}")
```

## In Dart

```sh
dart pub add nuclearlang
```

```dart
import 'package:nuclearlang/nuclearlang.dart';

Future<void> main() async {
  final result = await runNuclear('print(6 * 7)');
  print(result.output); // 42
}
```

`runNuclear` gives what the program printed (`output`), its errors (`errors`) and its `exitCode`. `interpreter()` gives
the path of the interpreter, to start it your own way. A program runs with the permissions of your process: run only
code you trust.

## How it works

The first run downloads the interpreter of this package's version (6 MB) from the
[releases of NuclearLang](https://github.com/nuclearlang/nuclearlang/releases), checks it against the SHA-256 this package
carries and keeps it in your user's cache. Later runs need no network. Linux, macOS and Windows, on x64 and arm64; it
uses the system's `tar` (Windows 10 or later has it).

This package runs programs. To build TypeScript, Dart or Python, or apps with Synapsis, install
[the whole NuclearLang](https://nuclearlang.github.io).

## License

Apache-2.0
