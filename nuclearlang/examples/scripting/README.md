# Exercises for scripts

Programs of the kind a programming contest asks for: each reads its standard input (`<name>.in`) and prints its answer
(`<name>.out`), the same in TypeScript, Dart and Python:

```sh
DIR=examples/scripting tools/stdlib-check.sh          # from nuclearlang/; or with names: ... forth grep
```

The cases and their answers are the official ones of
[Exercism's problem-specifications](https://github.com/exercism/problem-specifications) (commit `2d08173`), rewritten as
lines of text, never the output of Nuclear. `word_count` leaves out the cases of a sentence with a new line, and `forth`
the ones that run two programs at once.

Their license:

    The MIT License (MIT)

    Copyright (c) 2014, 2019, 2021 Exercism

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.
