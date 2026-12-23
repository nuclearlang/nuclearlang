// The topics about data: texts, lists, maps, classes, enums.
import { Topic } from './types';

export const DATA: Topic[] = [
  {
    id: 'texts',
    title: { en: 'Texts', es: 'Textos' },
    exercises: [
      {
        id: 'texts/shout',
        title: { en: 'Methods of a text', es: 'Métodos de un texto' },
        text: [
          { en: 'A text has its methods: `upper()`, `lower()`, `trim()` (no spaces at its ends), `length`, `replaceAll(a, b)`. They chain: `text.trim().lower()`.', es: 'Un texto tiene sus métodos: `upper()`, `lower()`, `trim()` (sin espacios en los extremos), `length`, `replaceAll(a, b)`. Se encadenan: `text.trim().lower()`.' },
          { en: 'Make `shout` give the text without the spaces around it, in capitals, with `!` at its end.', es: 'Haz que `shout` dé el texto sin los espacios de alrededor, en mayúsculas y con `!` al final.' },
        ],
        starter: 'shout(text: string) string\n  text\n',
        hint: { en: '`"${text.trim().upper()}!"`', es: '`"${text.trim().upper()}!"`' },
        solution: 'shout(text: string) string\n  "${text.trim().upper()}!"\n',
        cases: [{ call: 'shout("hello")', expect: 'HELLO!' }, { call: 'shout("  watch out ")', expect: 'WATCH OUT!' }],
      },
      {
        id: 'texts/initials',
        title: { en: 'Split and join', es: 'Separar y unir' },
        text: [
          { en: '`text.split(" ")` gives the list of its words, `list.join("")` makes one text of a list, and `word[0]` is the first character of a word.', es: '`text.split(" ")` da la lista de sus palabras, `list.join("")` hace un solo texto de una lista, y `word[0]` es el primer carácter de una palabra.' },
          { en: 'Make `initials("ana maria lopez")` give `AML`.', es: 'Haz que `initials("ana maria lopez")` dé `AML`.' },
        ],
        starter: 'initials(name: string) string\n  words = name.split(" ")\n  words.join("")\n',
        hint: { en: 'Turn each word into its first letter before joining: `words.map((w) => w[0].upper())`.', es: 'Convierte cada palabra en su primera letra antes de unir: `words.map((w) => w[0].upper())`.' },
        solution: 'initials(name: string) string\n  words = name.split(" ")\n  words.map((w) => w[0].upper()).join("")\n',
        cases: [{ call: 'initials("ana maria lopez")', expect: 'AML' }, { call: 'initials("luis")', expect: 'L' }],
      },
    ],
  },
  {
    id: 'lists',
    title: { en: 'Lists', es: 'Listas' },
    exercises: [
      {
        id: 'lists/evens',
        title: { en: 'filter and map', es: 'filter y map' },
        text: [
          { en: 'A list is written `[1, 2, 3]` and its type `int[]`. `filter` keeps the items a function says yes to, `map` changes each one. The function is a lambda: `(n) => n * 2`.', es: 'Una lista se escribe `[1, 2, 3]` y su tipo `int[]`. `filter` conserva los elementos a los que una función dice sí, `map` cambia cada uno. La función es una lambda: `(n) => n * 2`.' },
          { en: 'Make `evenSquares` give the squares of the even numbers only.', es: 'Haz que `evenSquares` dé los cuadrados solo de los números pares.' },
        ],
        starter: 'evenSquares(numbers: int[]) int[]\n  numbers.map((n) => n * n)\n',
        hint: { en: 'Filter first, then map: `numbers.filter((n) => n % 2 == 0).map(...)`.', es: 'Primero filtra, luego transforma: `numbers.filter((n) => n % 2 == 0).map(...)`.' },
        solution: 'evenSquares(numbers: int[]) int[]\n  numbers.filter((n) => n % 2 == 0).map((n) => n * n)\n',
        cases: [{ call: 'evenSquares([1, 2, 3, 4])', expect: '[4, 16]' }, { call: 'evenSquares([5, 7])', expect: '[]' }, { call: 'evenSquares([6])', expect: '[36]', hidden: true }],
      },
      {
        id: 'lists/average',
        title: { en: 'An empty list', es: 'Una lista vacía' },
        text: [
          { en: '`sum()`, `length` and `isEmpty` answer about a whole list. There is no `isNotEmpty`: it is `not list.isEmpty`.', es: '`sum()`, `length` e `isEmpty` responden sobre toda la lista. No existe `isNotEmpty`: es `not list.isEmpty`.' },
          { en: 'Make `average` give the mean of the numbers, and `0.0` for an empty list.', es: 'Haz que `average` dé la media de los números, y `0.0` para una lista vacía.' },
        ],
        starter: 'average(numbers: int[]) double\n  numbers.sum() / numbers.length\n',
        hint: { en: 'Leave early for the special case: `if numbers.isEmpty` then `return 0.0`.', es: 'Sal antes en el caso especial: `if numbers.isEmpty` con `return 0.0`.' },
        solution: 'average(numbers: int[]) double\n  if numbers.isEmpty\n    return 0.0\n  numbers.sum() / numbers.length\n',
        cases: [{ call: 'average([2, 4])', expect: '3.0' }, { call: 'average([1, 2, 6])', expect: '3.0' }, { call: 'average([])', expect: '0.0' }],
      },
      {
        id: 'lists/longest',
        title: { en: 'Walking a list', es: 'Recorrer una lista' },
        text: [
          { en: '`for word in words` gives each item in turn. A variable made before the loop keeps what was found so far.', es: '`for word in words` da cada elemento por turno. Una variable creada antes del bucle guarda lo encontrado hasta ahora.' },
          { en: 'Make `longest` give the longest word; the first one when two are as long; an empty text for an empty list.', es: 'Haz que `longest` dé la palabra más larga; la primera cuando dos miden igual; un texto vacío para una lista vacía.' },
        ],
        starter: 'longest(words: string[]) string\n  best = ""\n  for word in words\n    best = word\n  best\n',
        hint: { en: 'Keep the word only when it is longer: `if word.length > best.length`.', es: 'Guarda la palabra solo cuando es más larga: `if word.length > best.length`.' },
        solution: 'longest(words: string[]) string\n  best = ""\n  for word in words\n    if word.length > best.length\n      best = word\n  best\n',
        cases: [{ call: 'longest(["tea", "coffee", "milk"])', expect: 'coffee' }, { call: 'longest(["aa", "bb"])', expect: 'aa' }, { call: 'longest([])', expect: '' }],
      },
    ],
  },
  {
    id: 'maps',
    title: { en: 'Maps', es: 'Mapas' },
    exercises: [
      {
        id: 'maps/count',
        title: { en: 'Counting with a map', es: 'Contar con un mapa' },
        text: [
          { en: 'A map is written `{"tea": 3}` and its type `<string, int>`. `map[key]` reads a value, or `null` when the key is not there; `??` gives a value to use in its place: `counts[word] ?? 0`.', es: 'Un mapa se escribe `{"tea": 3}` y su tipo `<string, int>`. `map[key]` lee un valor, o `null` si la clave no está; `??` da un valor para usar en su lugar: `counts[word] ?? 0`.' },
          { en: 'Make `count(text, word)` say how many times a word is in a text.', es: 'Haz que `count(text, word)` diga cuántas veces está una palabra en un texto.' },
        ],
        starter: 'count(text: string, word: string) int\n  counts: <string, int> = {}\n  for w in text.split(" ")\n    counts[w] = 1\n  counts[word] ?? 0\n',
        hint: { en: 'Each time a word is seen, add one to what it had: `counts[w] = (counts[w] ?? 0) + 1`.', es: 'Cada vez que aparece una palabra, suma uno a lo que tenía: `counts[w] = (counts[w] ?? 0) + 1`.' },
        solution: 'count(text: string, word: string) int\n  counts: <string, int> = {}\n  for w in text.split(" ")\n    counts[w] = (counts[w] ?? 0) + 1\n  counts[word] ?? 0\n',
        cases: [{ call: 'count("a b a c a", "a")', expect: '3' }, { call: 'count("a b", "b")', expect: '1' }, { call: 'count("a b", "z")', expect: '0' }],
      },
      {
        id: 'maps/cheapest',
        title: { en: 'Keys and values', es: 'Claves y valores' },
        text: [
          { en: '`for name, price in prices` walks a map: each key with its value.', es: '`for name, price in prices` recorre un mapa: cada clave con su valor.' },
          { en: 'Make `cheapest` give the name with the lowest price (the menu is never empty).', es: 'Haz que `cheapest` dé el nombre con el precio más bajo (el menú nunca está vacío).' },
        ],
        starter: 'cheapest(prices: <string, int>) string\n  best = ""\n  lowest = 0\n  for name, price in prices\n    if price < lowest\n      best = name\n      lowest = price\n  best\n',
        hint: { en: 'Nothing is lower than 0, so nothing is ever kept. Take the first one whatever it costs: `if best == "" or price < lowest`.', es: 'Nada es menor que 0, así que nunca se guarda nada. Toma el primero cueste lo que cueste: `if best == "" or price < lowest`.' },
        solution: 'cheapest(prices: <string, int>) string\n  best = ""\n  lowest = 0\n  for name, price in prices\n    if best == "" or price < lowest\n      best = name\n      lowest = price\n  best\n',
        cases: [{ call: 'cheapest({"tea": 3, "coffee": 2, "juice": 4})', expect: 'coffee' }, { call: 'cheapest({"water": 1})', expect: 'water' }],
      },
    ],
  },
  {
    id: 'classes',
    title: { en: 'Classes', es: 'Clases' },
    exercises: [
      {
        id: 'classes/account',
        title: { en: 'A class', es: 'Una clase' },
        text: [
          { en: 'A class is a name with a capital and its header, which is its constructor: each parameter is a field. Other fields and the methods go in its block. An object is made by calling the class: `Account("Ana")`, with no `new`; a method reads a field by its name, with no `this`.', es: 'Una clase es un nombre con mayúscula y su cabecera, que es su constructor: cada parámetro es un campo. Los demás campos y los métodos van en su bloque. Un objeto se crea llamando a la clase: `Account("Ana")`, sin `new`; un método lee un campo por su nombre, sin `this`.' },
          { en: 'Give `Account` a method `withdraw(amount: int) boolean`: it takes the money and gives `true`, or changes nothing and gives `false` when there is not enough.', es: 'Dale a `Account` un método `withdraw(amount: int) boolean`: retira el dinero y da `true`, o no cambia nada y da `false` cuando no alcanza.' },
        ],
        starter: 'Account(owner: string)\n  balance: int = 0\n\n  deposit(amount: int) void\n    balance += amount\n',
        hint: { en: 'Inside the class, indented like `deposit`: leave early with `false` when `amount > balance`, else `balance -= amount` and `true`.', es: 'Dentro de la clase, indentado como `deposit`: sal antes con `false` cuando `amount > balance`; si no, `balance -= amount` y `true`.' },
        solution: 'Account(owner: string)\n  balance: int = 0\n\n  deposit(amount: int) void\n    balance += amount\n\n  withdraw(amount: int) boolean\n    if amount > balance\n      return false\n    balance -= amount\n    true\n',
        cases: [
          { before: 'a = Account("Ana")\na.deposit(50)', call: 'a.withdraw(20)', expect: 'true' },
          { before: 'a = Account("Ana")\na.deposit(50)\na.withdraw(20)', call: 'a.balance', expect: '30' },
          { before: 'a = Account("Ana")\na.deposit(10)\nrefused = a.withdraw(20)', call: '"${refused} ${a.balance}"', expect: 'false 10' },
        ],
      },
      {
        id: 'classes/shapes',
        title: { en: 'An interface', es: 'Una interfaz' },
        text: [
          { en: 'A block with only signatures is an interface: `Shape` says what every shape can do. A class takes it with `>`: `Square(side: double) > Shape`. A list of `Shape` holds any of them.', es: 'Un bloque que solo tiene firmas es una interfaz: `Shape` dice lo que toda figura sabe hacer. Una clase la toma con `>`: `Square(side: double) > Shape`. Una lista de `Shape` contiene cualquiera de ellas.' },
          { en: 'Add a class `Rectangle(width: double, height: double)` that is a `Shape`.', es: 'Añade una clase `Rectangle(width: double, height: double)` que sea un `Shape`.' },
        ],
        starter: 'Shape\n  area() double\n\nSquare(side: double) > Shape\n  area() double = side * side\n\ntotalArea(shapes: Shape[]) double\n  shapes.map((s) => s.area()).sum()\n',
        hint: { en: 'As `Square`: `Rectangle(width: double, height: double) > Shape` and below it `area() double = width * height`.', es: 'Como `Square`: `Rectangle(width: double, height: double) > Shape` y debajo `area() double = width * height`.' },
        solution: 'Shape\n  area() double\n\nSquare(side: double) > Shape\n  area() double = side * side\n\nRectangle(width: double, height: double) > Shape\n  area() double = width * height\n\ntotalArea(shapes: Shape[]) double\n  shapes.map((s) => s.area()).sum()\n',
        cases: [
          { call: 'Rectangle(2.0, 3.0).area()', expect: '6.0' },
          { before: 'shapes: Shape[] = [Square(2.0), Rectangle(1.0, 5.0)]', call: 'totalArea(shapes)', expect: '9.0' },
        ],
      },
    ],
  },
  {
    id: 'enums',
    title: { en: 'Enums and match', es: 'Enums y match' },
    exercises: [
      {
        id: 'enums/light',
        title: { en: 'match', es: 'match' },
        text: [
          { en: 'A block with only names is an enum: `Light.red`. `match` picks a branch by a value: `pattern -> value`, and `_` for the rest. Like `if`, it is a value.', es: 'Un bloque que solo tiene nombres es un enum: `Light.red`. `match` elige una rama según un valor: `patrón -> valor`, y `_` para el resto. Como `if`, es un valor.' },
          { en: 'Make `next` give the light that follows: red, then green, then yellow, then red again.', es: 'Haz que `next` dé la luz que sigue: rojo, luego verde, luego amarillo y otra vez rojo.' },
        ],
        starter: 'Light\n  red\n  yellow\n  green\n\nnext(light: Light) Light\n  match light\n    Light.red -> Light.green\n    _ -> Light.red\n',
        hint: { en: 'One branch is missing, before `_`: `Light.green -> Light.yellow`.', es: 'Falta una rama, antes de `_`: `Light.green -> Light.yellow`.' },
        solution: 'Light\n  red\n  yellow\n  green\n\nnext(light: Light) Light\n  match light\n    Light.red -> Light.green\n    Light.green -> Light.yellow\n    _ -> Light.red\n',
        cases: [{ call: 'next(Light.red)', expect: 'green' }, { call: 'next(Light.green)', expect: 'yellow' }, { call: 'next(Light.yellow)', expect: 'red' }],
      },
    ],
  },
];
