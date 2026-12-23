// The first topics of the tutorial: printing, variables, functions, conditions, loops.
import { Topic } from './types';

export const BASICS: Topic[] = [
  {
    id: 'start',
    title: { en: 'Start here', es: 'Empieza aquí' },
    exercises: [
      {
        id: 'start/hello',
        title: { en: 'Hello, Nuclear', es: 'Hola, Nuclear' },
        text: [
          { en: 'A Nuclear program is its lines, run from the top. `print(...)` writes a line. There is no `;` and no `main` is needed.', es: 'Un programa Nuclear son sus líneas, ejecutadas desde arriba. `print(...)` escribe una línea. No hay `;` y no hace falta `main`.' },
          { en: 'Change the program so it prints exactly `Hello, Nuclear!`. Press **Test** (Ctrl+Enter) to check it.', es: 'Cambia el programa para que imprima exactamente `Hello, Nuclear!`. Pulsa **Probar** (Ctrl+Enter) para comprobarlo.' },
        ],
        starter: 'print("Hello")\n',
        hint: { en: 'The text between the quotes is what is printed: write the whole greeting there.', es: 'El texto entre comillas es lo que se imprime: escribe ahí el saludo completo.' },
        solution: 'print("Hello, Nuclear!")\n',
        cases: [{ expect: 'Hello, Nuclear!' }],
      },
    ],
  },
  {
    id: 'variables',
    title: { en: 'Variables', es: 'Variables' },
    exercises: [
      {
        id: 'variables/assign',
        title: { en: 'A name for a value', es: 'Un nombre para un valor' },
        text: [
          { en: '`price = 40` makes a variable: no `let`, no `var`, no type to write (it is the type of its value). The same form gives it a new value later.', es: '`price = 40` crea una variable: sin `let`, sin `var`, sin escribir el tipo (es el de su valor). La misma forma le da otro valor después.' },
          { en: 'Make `total` the price plus the tax, so the program prints `42`.', es: 'Haz que `total` sea el precio más el impuesto, para que el programa imprima `42`.' },
        ],
        starter: 'price = 40\ntax = 2\ntotal = 0\nprint(total)\n',
        hint: { en: 'A value can be an expression: `total = price + tax`.', es: 'Un valor puede ser una expresión: `total = price + tax`.' },
        solution: 'price = 40\ntax = 2\ntotal = price + tax\nprint(total)\n',
        cases: [{ expect: '42' }],
      },
      {
        id: 'variables/text',
        title: { en: 'Values inside a text', es: 'Valores dentro de un texto' },
        text: [
          { en: 'A text is written between double quotes. `${...}` inside it puts a value there: `"total: ${price + tax}"`.', es: 'Un texto se escribe entre comillas dobles. `${...}` dentro pone un valor ahí: `"total: ${price + tax}"`.' },
          { en: 'Print `Ana is 30` using the two variables.', es: 'Imprime `Ana is 30` usando las dos variables.' },
        ],
        starter: 'name = "Ana"\nage = 30\nprint("name is age")\n',
        hint: { en: 'Wrap each variable: `"${name} is ${age}"`.', es: 'Envuelve cada variable: `"${name} is ${age}"`.' },
        solution: 'name = "Ana"\nage = 30\nprint("${name} is ${age}")\n',
        cases: [{ expect: 'Ana is 30' }],
      },
    ],
  },
  {
    id: 'functions',
    title: { en: 'Functions', es: 'Funciones' },
    exercises: [
      {
        id: 'functions/double',
        title: { en: 'A function', es: 'Una función' },
        text: [
          { en: 'A function is its name, its parameters with their types, and the type it gives: `double(n: int) int`. Its body is indented two spaces, and **its last line is its value**: `return` is only for leaving early.', es: 'Una función es su nombre, sus parámetros con sus tipos y el tipo que da: `double(n: int) int`. Su cuerpo va indentado dos espacios, y **su última línea es su valor**: `return` solo sirve para salir antes.' },
          { en: 'Make `double` give twice its number.', es: 'Haz que `double` dé el doble de su número.' },
        ],
        starter: 'double(n: int) int\n  n\n',
        hint: { en: 'The last line is the value: `n * 2`.', es: 'La última línea es el valor: `n * 2`.' },
        solution: 'double(n: int) int\n  n * 2\n',
        cases: [{ call: 'double(2)', expect: '4' }, { call: 'double(21)', expect: '42' }, { call: 'double(-3)', expect: '-6', hidden: true }],
      },
      {
        id: 'functions/greet',
        title: { en: 'One line, and a default', es: 'Una línea, y un valor por defecto' },
        text: [
          { en: 'A function of one expression is written on one line with `=`: `area(w: int, h: int) int = w * h`. A parameter with a value (`greeting: string = "Hello"`) can be left out, or given by its name: `greet("Ana", greeting = "Hi")`.', es: 'Una función de una sola expresión se escribe en una línea con `=`: `area(w: int, h: int) int = w * h`. Un parámetro con valor (`greeting: string = "Hello"`) se puede omitir, o dar por su nombre: `greet("Ana", greeting = "Hi")`.' },
          { en: 'Write `greet` so `greet("Ana")` gives `Hello, Ana!` and `greet("Ana", greeting = "Hi")` gives `Hi, Ana!`.', es: 'Escribe `greet` para que `greet("Ana")` dé `Hello, Ana!` y `greet("Ana", greeting = "Hi")` dé `Hi, Ana!`.' },
        ],
        starter: 'greet(name: string) string = "Hello"\n',
        hint: { en: 'Add the second parameter with its default, and build the text: `"${greeting}, ${name}!"`.', es: 'Añade el segundo parámetro con su valor por defecto y arma el texto: `"${greeting}, ${name}!"`.' },
        solution: 'greet(name: string, greeting: string = "Hello") string = "${greeting}, ${name}!"\n',
        cases: [{ call: 'greet("Ana")', expect: 'Hello, Ana!' }, { call: 'greet("Ana", greeting = "Hi")', expect: 'Hi, Ana!' }, { call: 'greet("Luis", greeting = "Bye")', expect: 'Bye, Luis!', hidden: true }],
      },
    ],
  },
  {
    id: 'conditions',
    title: { en: 'Conditions', es: 'Condiciones' },
    exercises: [
      {
        id: 'conditions/sign',
        title: { en: 'if and else', es: 'if y else' },
        text: [
          { en: '`if` has no brackets and no braces: its condition, then its indented lines; `else if` and `else` the same. An `if` is a value: the last line of the branch that runs. The words are `and`, `or`, `not`; equal is `==`.', es: '`if` no lleva paréntesis ni llaves: su condición y luego sus líneas indentadas; `else if` y `else` igual. Un `if` es un valor: la última línea de la rama que se ejecuta. Las palabras son `and`, `or`, `not`; igual es `==`.' },
          { en: 'Make `sign` give `negative`, `zero` or `positive`.', es: 'Haz que `sign` dé `negative`, `zero` o `positive`.' },
        ],
        starter: 'sign(n: int) string\n  if n < 0\n    "negative"\n  else\n    "positive"\n',
        hint: { en: 'Add a branch between the two: `else if n == 0` with `"zero"` below it.', es: 'Añade una rama entre las dos: `else if n == 0` con `"zero"` debajo.' },
        solution: 'sign(n: int) string\n  if n < 0\n    "negative"\n  else if n == 0\n    "zero"\n  else\n    "positive"\n',
        cases: [{ call: 'sign(-5)', expect: 'negative' }, { call: 'sign(0)', expect: 'zero' }, { call: 'sign(7)', expect: 'positive' }],
      },
      {
        id: 'conditions/ticket',
        title: { en: 'Leaving early', es: 'Salir antes' },
        text: [
          { en: '`return` leaves a function at once. It keeps the special cases at the top and the normal case at the end, as the last line.', es: '`return` sale de una función de inmediato. Deja los casos especiales arriba y el caso normal al final, como última línea.' },
          { en: 'A ticket costs 10. It is free under 5 years or from 65, and half price for a student. Write `ticket`.', es: 'Una entrada cuesta 10. Es gratis para menores de 5 años o desde los 65, y a mitad de precio para un estudiante. Escribe `ticket`.' },
        ],
        starter: 'ticket(age: int, student: boolean) int\n  10\n',
        hint: { en: 'Two early exits: `if age < 5 or age >= 65` then `return 0`; `if student` then `return 5`. The last line stays `10`.', es: 'Dos salidas tempranas: `if age < 5 or age >= 65` con `return 0`; `if student` con `return 5`. La última línea sigue siendo `10`.' },
        solution: 'ticket(age: int, student: boolean) int\n  if age < 5 or age >= 65\n    return 0\n  if student\n    return 5\n  10\n',
        cases: [{ call: 'ticket(30, false)', expect: '10' }, { call: 'ticket(3, false)', expect: '0' }, { call: 'ticket(20, true)', expect: '5' }, { call: 'ticket(65, true)', expect: '0', hidden: true }],
      },
    ],
  },
  {
    id: 'loops',
    title: { en: 'Loops', es: 'Bucles' },
    exercises: [
      {
        id: 'loops/sum',
        title: { en: 'for and a range', es: 'for y un rango' },
        text: [
          { en: '`for i in 0..n` runs its lines with `i` from 0 to n - 1: a range does not include its end. `+=` adds to a variable.', es: '`for i in 0..n` ejecuta sus líneas con `i` de 0 a n - 1: un rango no incluye su final. `+=` suma a una variable.' },
          { en: 'Make `sumTo(n)` give 1 + 2 + … + n.', es: 'Haz que `sumTo(n)` dé 1 + 2 + … + n.' },
        ],
        starter: 'sumTo(n: int) int\n  total = 0\n  for i in 0..n\n    total += 1\n  total\n',
        hint: { en: '`i` goes from 0 to n - 1, so the number to add is `i + 1`.', es: '`i` va de 0 a n - 1, así que el número a sumar es `i + 1`.' },
        solution: 'sumTo(n: int) int\n  total = 0\n  for i in 0..n\n    total += i + 1\n  total\n',
        cases: [{ call: 'sumTo(4)', expect: '10' }, { call: 'sumTo(100)', expect: '5050' }, { call: 'sumTo(0)', expect: '0', hidden: true }],
      },
      {
        id: 'loops/digits',
        title: { en: 'while', es: 'while' },
        text: [
          { en: '`while` repeats its lines while its condition holds. `a ~/ b` is the division that gives an `int` (`7 ~/ 2` is 3); `/` gives a `double`.', es: '`while` repite sus líneas mientras su condición se cumple. `a ~/ b` es la división que da un `int` (`7 ~/ 2` es 3); `/` da un `double`.' },
          { en: 'Make `digits(n)` count the digits of a positive number: `digits(1234)` is 4.', es: 'Haz que `digits(n)` cuente los dígitos de un número positivo: `digits(1234)` es 4.' },
        ],
        starter: 'digits(n: int) int\n  count = 1\n  rest = n\n  while rest >= 10\n    count += 1\n  count\n',
        hint: { en: 'The loop never ends: `rest` does not change. Take a digit away each turn with `rest = rest ~/ 10`.', es: 'El bucle no termina nunca: `rest` no cambia. Quita un dígito en cada vuelta con `rest = rest ~/ 10`.' },
        solution: 'digits(n: int) int\n  count = 1\n  rest = n\n  while rest >= 10\n    count += 1\n    rest = rest ~/ 10\n  count\n',
        cases: [{ call: 'digits(7)', expect: '1' }, { call: 'digits(1234)', expect: '4' }, { call: 'digits(100000)', expect: '6', hidden: true }],
      },
    ],
  },
];
