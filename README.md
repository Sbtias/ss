# SoftynScript 3.0.0

SoftynScript is a small scripting language. Version 3 moves the official interpreter and command-line tools from Python to Rust. The Windows desktop IDE is being rebuilt with C# and WPF.

## Architecture

- Rust in native/: lexer, parser, interpreter, module loader, bytecode, standard library and ss CLI.
- C# / WPF in ide/SoftynScript.IDE/: Windows IDE with project tree, syntax highlighting, editor, diagnostics/output, file operations and Run/Check commands.
- VS Code extension in vscode-extension/: language configuration, syntax colors, snippets and completions.
- Python in src/sbtlang/: legacy 2.x implementation retained for old projects. It is no longer the official 3.x runtime.

## Language features in the Rust runtime

The native interpreter supports variables and type annotations (int8, int16, int32, int64, float32, float64, double, string, bool, dict), numbers, strings, booleans, arithmetic, comparisons, logical operators, assignment, dictionary literals and properties, dictionary methods, functions, typed parameters and return values, recursion, if / else, while, break, continue, classes, fields, methods, this, enums, string startswith, console output and input, conversions, len, math functions, langkit, and project-local use modules.

The old Tkinter-based console.to_app and console.to_game window APIs are not yet available in the native runtime. Calling them returns an explicit migration error instead of silently doing nothing. Their native UI/game API needs a separate design.

## Quick start (Windows)

Install the Rust stable toolchain and .NET 8 SDK.

Build the runtime from the native folder with cargo test and cargo build --release. The executable is native/target/release/ss.exe.

Run a source file with: ss run main.ss

CLI commands:

- ss help
- ss version
- ss run main.ss
- ss check main.ss
- ss compile main.ss
- ss compile main.ss -o build/main.sbc
- ss exec build/main.sbc
- ss new MyProgram
- ss new my_library --library

The check command parses and validates source without executing it. The compile command writes SBTBC bytecode format version 2. The exec command runs that bytecode. Version 1 bytecode produced by the old Python runtime is not compatible with version 2.

## Example

    use "math";

    fn square_root(value double) -> double {
        return math.sqrt(value);
    }

    fn main() {
        let string language = "SoftynScript";
        let int32 answer = 6 * 7;

        if answer == 42 {
            console.println("Hello from " + language);
        }

        console.println(square_root(81));
    }

    main();

## Modules

Put project modules in a libs directory beside the source file:

    MyProgram/
      main.ss
      libs/
        tools.ss

Import a module with use "tools";. Built-in modules math and langkit are always available and can also be named in a use statement.

## Windows IDE

Run the WPF IDE from the repository root with dotnet run --project .\ide\SoftynScript.IDE\SoftynScript.IDE.csproj.

Publish a self-contained Windows build with dotnet publish .\ide\SoftynScript.IDE\SoftynScript.IDE.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true.

Place ss.exe beside the published IDE executable. The GitHub Actions workflow builds the Rust runtime, bundles it with the IDE and uploads a SoftynScript-Studio-Windows artifact.

## Development checks

From native/, run cargo fmt --check, cargo test and cargo build --release.

The Windows workflow also restores and publishes the WPF project. The Python source remains available as legacy 2.x code, but new 3.x development belongs in Rust and C#.
