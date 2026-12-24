# SoftynScript 2.3.0

SoftynScript is a small brace-based programming language with an interpreter, portable bytecode compiler, VS Code IntelliSense and a standalone desktop IDE.

## Install on Windows

Download the latest SoftynScript-Setup.exe from the GitHub Actions artifacts. The installer includes the ss command, the SoftynScript IDE and the VS Code extension.

## Quick start

Every simple statement ends with a semicolon. Function, class, enum and control-flow blocks close with } and do not need a semicolon after the block.

~~~ss
use "math";

let int32 age = 13;
let string name = "SBT";

fn greet(who string) {
    console.println("Hello, " + who);
}

fn main() {
    greet(name);
    console.println(math.sqrt(81));
}

main();
~~~

## Commands

~~~powershell
ss run main.ss
ss check main.ss
ss compile main.ss -o main.sbc
ss exec main.sbc
ss ide
ss new_program MyProgram
ss new_program MyLibrary -libreria
~~~

- run: execute source code.
- check: parse and validate source code without running it.
- compile: compile to portable JSON bytecode (.sbc).
- exec: execute compiled bytecode.
- ide: open the desktop IDE.
- new_program: create a starter program or a library.

## Imports

Import built-in modules or project libraries with use:

~~~ss
use "math";
use "langkit";
use "tools";
~~~

Project libraries are stored in libs/. For example, use "tools"; loads libs/tools.ss. Imports are written on their own line and must end in a semicolon. The old --include --"name!" syntax is no longer supported.

## Statements and semicolons

A semicolon is required after variable declarations, assignments, function calls, expression statements and return statements.

~~~ss
let int32 score = 10;
let string playerName = "Alex";
score = score + 5;
console.println(playerName);
return score;
~~~

Block statements do not need a trailing semicolon:

~~~ss
if score > 10 {
    console.println("High score");
} else {
    console.println("Keep playing");
}

while score > 0 {
    score = score - 1;
}
~~~

## Language basics

- Types: int8, int16, int32, int64, float32, float64, double, string, bool, dict.
- Variables: let int32 score = 10; or let score: int32 = 10;.
- Functions: fn add(a int32, b int32) -> int32 { return a + b; }.
- Private functions: pv fn helper() { ... }.
- Public functions: pb fn api() { ... }.
- Conditions: if condition { ... } else { ... }.
- Loops: while condition { ... }.
- Output: console.println(value); and console.print(value);.
- Input: let string name = console.input("Name: ");
- String prefix check: name.startswith("Al").
- Comments: // line and /* block */.

## Tables / dictionaries

~~~ss
let dict player = {
    "name": "Alex",
    "score": 10
};
player.score = 25;
console.println(player.get("name"));
console.println(player.score);
console.println(player.has("name"));
~~~

Dictionaries support .get(), .set(), .remove(), .has(), .keys(), .values() and .size().

## Enums

~~~ss
enum Direction {
    NORTH: "north",
    SOUTH: "south",
    EAST: "east",
    WEST: "west"
}

let Direction current = Direction.NORTH;
console.println(current);
~~~

## Classes

~~~ss
class Player {
    let string name = "Player";
    let int32 health = 100;

    fn damage(amount int32) {
        this.health = this.health - amount;
    }
}

let Player player = Player();
player.damage(10);
console.println(player.health);
~~~

## Desktop applications

~~~ss
let app = console.to_app.new();
app.title("My first app");
app.size(640, 480);
app.label("Welcome to SoftynScript");
app.button("Start");
app.run();
~~~

## 2D drawing window

~~~ss
let game = console.to_game.new();
game.size(800, 600);
game.background("#202020");
game.rect(100, 100, 120, 80, "orange");
game.circle(300, 180, 35, "cyan");
game.text(400, 80, "My game", "white", 24);
game.run();
~~~

These desktop APIs use Python Tkinter. They provide a basic window and drawing canvas, not a full game engine.

## Desktop IDE

The Windows installer includes SoftynScript IDE. It provides:

- .ss source editor with syntax highlighting.
- Autocomplete for keywords, types, built-ins, variables and known API members.
- Open, save and create source files.
- Run source code and view console output.
- Check syntax and show diagnostics.
- Compile source to .sbc.
- Run existing .sbc bytecode.

Open it from the Start Menu or run ss ide. Use Ctrl+Space for autocomplete and F5 to run the current file.

## Compiler

The compiler emits portable SBT bytecode (.sbc) in JSON format. The interpreter executes source files and bytecode. This is a bytecode compiler, not a native machine-code compiler.

## VS Code

The installer includes the SoftynScript .vsix extension with syntax highlighting, snippets and IntelliSense for local variables, functions, classes, enums, members and imported libraries.

## Build from source

Requires Python 3.11+:

~~~powershell
py -m pip install -e .
ss ide
ss run examples/hello.ss
~~~

The Windows GitHub Actions workflow builds ss.exe, ss-ide.exe, the VS Code extension and the Windows installer.
