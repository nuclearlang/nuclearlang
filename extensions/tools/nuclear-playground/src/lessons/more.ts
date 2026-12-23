// The last topics: errors as values, null, functions as values, asynchronous code, and the challenges.
import { Topic } from './types';

const SHOW = 'show(r: Result<string, int>) string\n  match r\n    Ok(v) -> "ok ${v}"\n    Err(e) -> "error: ${e}"';

export const MORE: Topic[] = [
  {
    id: 'results',
    title: { en: 'Errors as values', es: 'Errores como valores' },
    exercises: [
      {
        id: 'results/divide',
        title: { en: 'Ok and Err', es: 'Ok y Err' },
        text: [
          { en: 'A function that can fail says so in its type: `Result<string, int>` is an error of type `string` or a value of type `int` (the error first). It gives `Ok(value)` or `Err(error)`, and `match` reads both.', es: 'Una función que puede fallar lo dice en su tipo: `Result<string, int>` es un error de tipo `string` o un valor de tipo `int` (el error primero). Da `Ok(valor)` o `Err(error)`, y `match` lee ambos.' },
          { en: 'Make `divide` give `Err("division by zero")` when `b` is 0, and the whole division otherwise.', es: 'Haz que `divide` dé `Err("division by zero")` cuando `b` es 0, y la división entera en otro caso.' },
        ],
        starter: 'divide(a: int, b: int) Result<string, int>\n  Ok(a ~/ b)\n',
        hint: { en: 'Leave early with the error: `if b == 0` then `return Err("division by zero")`.', es: 'Sal antes con el error: `if b == 0` con `return Err("division by zero")`.' },
        solution: 'divide(a: int, b: int) Result<string, int>\n  if b == 0\n    return Err("division by zero")\n  Ok(a ~/ b)\n',
        cases: [{ before: SHOW, call: 'show(divide(7, 2))', expect: 'ok 3' }, { before: SHOW, call: 'show(divide(1, 0))', expect: 'error: division by zero' }],
      },
      {
        id: 'results/chain',
        title: { en: 'An error goes up by itself', es: 'Un error sube solo' },
        text: [
          { en: 'Inside a function that gives a `Result`, `x = call()` takes the value of an `Ok`; an `Err` ends the function with that error. No `try`, no `if` for each step.', es: 'Dentro de una función que da un `Result`, `x = call()` toma el valor de un `Ok`; un `Err` termina la función con ese error. Sin `try`, sin un `if` por cada paso.' },
          { en: '`half` refuses odd numbers. Write `quarter(n)` with it: half of the half.', es: '`half` rechaza los números impares. Escribe `quarter(n)` con ella: la mitad de la mitad.' },
        ],
        starter: 'half(n: int) Result<string, int>\n  if n % 2 == 1\n    return Err("${n} is odd")\n  Ok(n ~/ 2)\n\nquarter(n: int) Result<string, int>\n  Ok(n)\n',
        hint: { en: 'Two lines: `h = half(n)` (an error leaves here), then `half(h)` as the value.', es: 'Dos líneas: `h = half(n)` (un error sale aquí) y luego `half(h)` como valor.' },
        solution: 'half(n: int) Result<string, int>\n  if n % 2 == 1\n    return Err("${n} is odd")\n  Ok(n ~/ 2)\n\nquarter(n: int) Result<string, int>\n  h = half(n)\n  half(h)\n',
        cases: [{ before: SHOW, call: 'show(quarter(8))', expect: 'ok 2' }, { before: SHOW, call: 'show(quarter(6))', expect: 'error: 3 is odd' }, { before: SHOW, call: 'show(quarter(5))', expect: 'error: 5 is odd' }],
      },
    ],
  },
  {
    id: 'nulls',
    title: { en: 'Values that may be missing', es: 'Valores que pueden faltar' },
    exercises: [
      {
        id: 'nulls/nickname',
        title: { en: '? and ??', es: '? y ??' },
        text: [
          { en: 'A type with `?` may be `null`: `string?`. `a ?? b` is `a`, or `b` when `a` is null. `a?.length` is the length, or null when `a` is null.', es: 'Un tipo con `?` puede ser `null`: `string?`. `a ?? b` es `a`, o `b` cuando `a` es null. `a?.length` es la longitud, o null cuando `a` es null.' },
          { en: 'Make `display` give the nickname in capitals when there is one, and the name when there is none.', es: 'Haz que `display` dé el apodo en mayúsculas cuando lo hay, y el nombre cuando no.' },
        ],
        starter: 'display(name: string, nick: string?) string\n  name\n',
        hint: { en: '`nick?.upper()` is null without a nickname; `??` then gives the name: `nick?.upper() ?? name`.', es: '`nick?.upper()` es null sin apodo; `??` da entonces el nombre: `nick?.upper() ?? name`.' },
        solution: 'display(name: string, nick: string?) string\n  nick?.upper() ?? name\n',
        cases: [{ call: 'display("Ana", "ani")', expect: 'ANI' }, { call: 'display("Luis", null)', expect: 'Luis' }],
      },
    ],
  },
  {
    id: 'lambdas',
    title: { en: 'Functions as values', es: 'Funciones como valores' },
    exercises: [
      {
        id: 'lambdas/twice',
        title: { en: 'A function as a parameter', es: 'Una función como parámetro' },
        text: [
          { en: 'A function is a value: its type is written `(n: int) => int`, and it is called like any other. A lambda is such a value written in place: `(n) => n + 3`.', es: 'Una función es un valor: su tipo se escribe `(n: int) => int`, y se llama como cualquier otra. Una lambda es ese valor escrito en el sitio: `(n) => n + 3`.' },
          { en: 'Make `twice` apply `f` two times: `twice((n) => n + 3, 1)` is 7.', es: 'Haz que `twice` aplique `f` dos veces: `twice((n) => n + 3, 1)` es 7.' },
        ],
        starter: 'twice(f: (n: int) => int, n: int) int\n  f(n)\n',
        hint: { en: 'Give the result of the first call to the second: `f(f(n))`.', es: 'Dale el resultado de la primera llamada a la segunda: `f(f(n))`.' },
        solution: 'twice(f: (n: int) => int, n: int) int\n  f(f(n))\n',
        cases: [{ call: 'twice((n) => n + 3, 1)', expect: '7' }, { call: 'twice((n) => n * n, 3)', expect: '81' }],
      },
    ],
  },
  {
    id: 'async',
    title: { en: 'Asynchronous code', es: 'Código asíncrono' },
    exercises: [
      {
        id: 'async/both',
        title: { en: '~ waits', es: '~ espera' },
        text: [
          { en: '`~` before a call waits for it; a function that waits is asynchronous by itself. `~awaitAll([a(), b()])` runs the calls at the same time and gives the list of their values.', es: '`~` delante de una llamada la espera; una función que espera es asíncrona por sí sola. `~awaitAll([a(), b()])` ejecuta las llamadas a la vez y da la lista de sus valores.' },
          { en: '`price` takes a moment. Make `total` ask the three prices at the same time and give their sum.', es: '`price` tarda un momento. Haz que `total` pida los tres precios a la vez y dé su suma.' },
        ],
        starter: '~price(item: string) int\n  ~delay(50)\n  item.length\n\n~total(items: string[]) int\n  0\n',
        hint: { en: 'Make the calls with `map`, wait for all, add: `(~awaitAll(items.map((i) => price(i)))).sum()`.', es: 'Haz las llamadas con `map`, espera todas, suma: `(~awaitAll(items.map((i) => price(i)))).sum()`.' },
        solution: '~price(item: string) int\n  ~delay(50)\n  item.length\n\n~total(items: string[]) int\n  (~awaitAll(items.map((i) => price(i)))).sum()\n',
        cases: [{ call: '~total(["tea", "milk", "coffee"])', expect: '13' }, { call: '~total([])', expect: '0' }],
      },
    ],
  },
  {
    id: 'challenges',
    title: { en: 'Challenges', es: 'Retos' },
    exercises: [
      {
        id: 'challenges/fizzbuzz',
        title: { en: 'FizzBuzz', es: 'FizzBuzz' },
        text: [
          { en: 'No new rule here: only what you know.', es: 'Aquí no hay regla nueva: solo lo que ya sabes.' },
          { en: 'Write `fizzbuzz(n)`: `Fizz` for a multiple of 3, `Buzz` for a multiple of 5, `FizzBuzz` for both, and the number as a text otherwise.', es: 'Escribe `fizzbuzz(n)`: `Fizz` para un múltiplo de 3, `Buzz` para uno de 5, `FizzBuzz` para ambos, y el número como texto en otro caso.' },
        ],
        starter: 'fizzbuzz(n: int) string\n  "${n}"\n',
        hint: { en: 'Check both first: `if n % 15 == 0`, then 3, then 5; the number is the last branch.', es: 'Comprueba primero ambos: `if n % 15 == 0`, luego 3, luego 5; el número es la última rama.' },
        solution: 'fizzbuzz(n: int) string\n  if n % 15 == 0\n    "FizzBuzz"\n  else if n % 3 == 0\n    "Fizz"\n  else if n % 5 == 0\n    "Buzz"\n  else\n    "${n}"\n',
        cases: [{ call: 'fizzbuzz(3)', expect: 'Fizz' }, { call: 'fizzbuzz(10)', expect: 'Buzz' }, { call: 'fizzbuzz(30)', expect: 'FizzBuzz' }, { call: 'fizzbuzz(7)', expect: '7' }, { call: '(1..16).map((n) => fizzbuzz(n)).join(" ")', expect: '1 2 Fizz 4 Buzz Fizz 7 8 Fizz Buzz 11 Fizz 13 14 FizzBuzz', hidden: true }],
      },
      {
        id: 'challenges/palindrome',
        title: { en: 'Palindromes', es: 'Palíndromos' },
        text: [
          { en: 'A palindrome reads the same both ways. `text.split("")` gives its characters and `list.reversed()` the list from its end.', es: 'Un palíndromo se lee igual en los dos sentidos. `text.split("")` da sus caracteres y `list.reversed()` la lista desde el final.' },
          { en: 'Write `isPalindrome`, ignoring capitals and spaces: `Never odd or even` is one.', es: 'Escribe `isPalindrome`, sin contar mayúsculas ni espacios: `Never odd or even` lo es.' },
        ],
        starter: 'isPalindrome(text: string) boolean\n  false\n',
        hint: { en: 'Clean first: `clean = text.lower().replaceAll(" ", "")`; then compare it with `clean.split("").reversed().join("")`.', es: 'Primero limpia: `clean = text.lower().replaceAll(" ", "")`; luego compáralo con `clean.split("").reversed().join("")`.' },
        solution: 'isPalindrome(text: string) boolean\n  clean = text.lower().replaceAll(" ", "")\n  clean == clean.split("").reversed().join("")\n',
        cases: [{ call: 'isPalindrome("level")', expect: 'true' }, { call: 'isPalindrome("Never odd or even")', expect: 'true' }, { call: 'isPalindrome("nuclear")', expect: 'false' }, { call: 'isPalindrome("")', expect: 'true', hidden: true }],
      },
      {
        id: 'challenges/inventory',
        title: { en: 'An inventory', es: 'Un inventario' },
        text: [
          { en: 'A class, a map and a `Result` together.', es: 'Una clase, un mapa y un `Result` juntos.' },
          { en: 'Give `Inventory` a method `take(item: string, count: int) Result<string, int>`: it takes that many from the stock and gives what is left, or `Err("not enough <item>")` and changes nothing when there are fewer (an item it never had has 0).', es: 'Dale a `Inventory` un método `take(item: string, count: int) Result<string, int>`: retira esa cantidad de las existencias y da lo que queda, o `Err("not enough <item>")` sin cambiar nada cuando hay menos (un artículo que nunca tuvo tiene 0).' },
        ],
        starter: 'Inventory()\n  stock: <string, int> = {}\n\n  add(item: string, count: int) void\n    stock[item] = (stock[item] ?? 0) + count\n',
        hint: { en: 'Read what there is (`have = stock[item] ?? 0`); leave early with `Err("not enough ${item}")` when `count > have`; else write `stock[item] = have - count` and give `Ok(have - count)`.', es: 'Lee lo que hay (`have = stock[item] ?? 0`); sal antes con `Err("not enough ${item}")` cuando `count > have`; si no, escribe `stock[item] = have - count` y da `Ok(have - count)`.' },
        solution: 'Inventory()\n  stock: <string, int> = {}\n\n  add(item: string, count: int) void\n    stock[item] = (stock[item] ?? 0) + count\n\n  take(item: string, count: int) Result<string, int>\n    have = stock[item] ?? 0\n    if count > have\n      return Err("not enough ${item}")\n    stock[item] = have - count\n    Ok(have - count)\n',
        cases: [
          { before: `${SHOW}\ninv = Inventory()\ninv.add("tea", 5)`, call: 'show(inv.take("tea", 2))', expect: 'ok 3' },
          { before: `${SHOW}\ninv = Inventory()\ninv.add("tea", 5)\nfirst = inv.take("tea", 9)`, call: '"${show(first)}, ${show(inv.take("tea", 5))}"', expect: 'error: not enough tea, ok 0' },
          { before: `${SHOW}\ninv = Inventory()`, call: 'show(inv.take("milk", 1))', expect: 'error: not enough milk', hidden: true },
        ],
      },
    ],
  },
];
