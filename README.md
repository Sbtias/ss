# SoftynScript

SoftynScript is a small, brace-based programming language with its own interpreter and bytecode compiler.

## Install (Windows)
Download **SoftynScript-Setup.exe** from the latest GitHub Actions artifact or Releases. The installer adds `sbt` to PATH.

## Quick start
```ss
--include --"math!"

let int16 age = 13
let string name = "SBT"

fn greet(who string) {
    console.println("Hello, " + who)
}

fn main() {
    greet(name)
    console.println(math.sqrt(81))
}

main()
```

Run source: `ss run hello.ss`  
Compile bytecode: `ss compile hello.ss -o hello.sbc`  
Run bytecode: `ss exec hello.sbc`  
Check syntax: `ss check hello.ss`
Create a project: `ss new_program MyProgram`
Create a library: `ss new_program MyLibrary -libreria` (creates `libs/MyLibrary.ss`)

## Language basics
- Typed-first declarations: `let int16 name = "Sebas"`.
- Numeric types: `int8`, `int16`, `int32`, `int64`, `float32`, `float64`, and `double` (`double` is an alias for a 64-bit floating-point value).
- Enums: `enum Direction { North, South, East, West }`, accessed with `Direction.North`.
- Classes: define fields and methods with `class Player { let string name = "Player" fn damage(int32 amount) { this.health = this.health - amount } }`; instantiate with `let Player player = Player()` and access members with `player.name` or `player.damage(10)`.
- Use typed-first declarations such as `let int16 age = 13` (the older `let age: int16 = 13` form is also accepted).
- Variables: `let count: int32 = 10` (also accepts `let count int32 = 10`)
- Types: `int8`, `int16`, `int32`, `int64`, `float32`, `float64`, `string`, `bool`
- Functions: `fn add(a int32, b int32) -> int32 { return a + b }`
- Conditions: `if condition { ... } else { ... }`
- Loops: `while condition { ... }`
- Output: `console.println(value)` and `console.print(value)`
- Input: `console.input("Prompt: ")` reads a line and returns a string. Typed numeric variables convert valid numeric input automatically, for example `let age: int16 = console.input("Age: ")`. Invalid numeric input produces an SBT error.
- Prefix check: `console.startswith(text, prefix)` returns `true` if `text` begins with `prefix`, otherwise `false`.
- Comments: `// line` and `/* block */`

## Creating programs and libraries

Run `ss new_program MyProgram` to create `MyProgram/main.ss`. To create a reusable library, run `ss new_program MyLibrary -libreria`; SBT creates `libs/MyLibrary.ss` with a starter `hello()` function. Include it in a source file with `--include --"MyLibrary!"`.

## Libraries
A source file can include another SBT file with:
```ss
--include --"math!"
```
The loader checks the built-in standard library and then the project's `libs/` folder. For example, `--include --"tools!"` loads `libs/tools.ss`. Included files are loaded once.

## Compiler
The compiler emits portable SBT bytecode (`.sbc`). The interpreter executes both source files and bytecode. This is a bytecode compiler, not a native machine-code compiler.

## VS Code
The Windows installer includes the `.vsix` and automatically installs it in Visual Studio Code when a supported VS Code installation is detected. If VS Code is not detected, install `softynscript-2.0.0.vsix` manually through **Extensions → ... → Install from VSIX**.

## Build from source
Requires Python 3.11+:
```powershell
py -m pip install -r requirements.txt
py -m pip install -e .
ss run examples/hello.ss
```

The Windows workflow builds `ss.exe`, packages the VS Code extension, and includes both in `SoftynScript-Setup.exe`.


## Building a language with langkit

SBT includes the `langkit` library for describing a new language. Add `--include --"langkit!"`, call `langkit.create(name, extension)`, then add keywords, types, operators and regex token rules with `langkit.keyword`, `langkit.type`, `langkit.operator` and `langkit.rule`. `langkit.tokenize(source)` tokenizes source text using the declared rules and returns JSON tokens. `langkit.build()` returns a JSON language specification and `langkit.save(path)` writes it to disk. The VS Code extension completes built-in and project libraries after `--include`, and suggests functions from included `.ss` libraries.

## String prefix checks

Use `console.startswith(text, prefix)` to check whether a string begins with a letter or a longer prefix. It returns a boolean, so it works directly in an `if` condition:

```ss
let command: string = "start"

if console.startswith(command, "s") {
    console.println("The command starts with S")
} else {
    console.println("The command does not start with S")
}
```

The prefix can contain more than one character, for example `console.startswith(command, "sta")`.


## Dictionaries

Use `dict` to declare a dictionary. Keys can be strings, numbers or identifiers. Dictionaries support `.get()`, `.set()`, `.remove()`, `.has()`, `.keys()`, `.values()` and `.size()`.

```ss
let dict player = {"name": "Alex", "score": 10}
console.println(player.get("name"))
player.set("score", 25)
console.println(player.score)
console.println(player.has("name"))
console.println(player.keys())
```

## Desktop applications

`console.to_app.new()` creates a basic desktop window. Add a title, set its dimensions, add labels or buttons, and call `run()`.

```ss
let app = console.to_app.new()
app.title("My first app")
app.size(640, 480)
app.label("Welcome to SoftynScript")
app.button("Close")
app.run()
```

## 2D game window

`console.to_game.new()` creates a window with a drawing canvas and basic shapes.

```ss
let game = console.to_game.new()
game.size(800, 600)
game.background("#202020")
game.rect(100, 100, 120, 80, "orange")
game.circle(300, 180, 35, "cyan")
game.text(400, 80, "My game", "white", 24)
game.run()
```

These APIs use Python Tkinter, so Tkinter must be installed. This is a basic window and drawing API, not a complete game engine.
