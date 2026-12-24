# SoftynScript 3.0.0 (native migration)

SoftynScript is transitioning from its original Python interpreter to a native toolchain.

## Architecture

- **Rust (`native/`)**: native lexer, expression parser, runtime preview and `ss` CLI.
- **C# / WPF (`ide/SoftynScript.IDE/`)**: new Windows desktop IDE shell.
- **VS Code extension (`vscode-extension/`)**: syntax highlighting, snippets and editor integration.
- **Python (`src/sbtlang/`)**: legacy 2.x runtime kept temporarily for compatibility while features are ported.

> **Migration status:** incremental migration, not feature parity. The native preview currently supports `let` declarations, literals, arithmetic, comparisons, variables, `use "module";`, and `console.print/println`. Functions, classes, enums, dictionaries, graphical APIs and the full 2.x standard library still need to be ported. The WPF IDE is an initial editor shell and expects `ss.exe` on PATH.

## Native CLI (Windows)

Install Rust stable, then:

```powershell
cd native
cargo test
cargo build --release
.\target\release\ss.exe version
.\target\release\ss.exe run ..\examples\native_hello.ss
```

Commands:

```powershell
ss version
ss run program.ss
ss check program.ss
```

## Native example

```ss
let int32 age = 13;
let string language = "SoftynScript";
console.println("Hello from " + language);
console.println(age + 1);
```

## Windows IDE

Build with the .NET 8 SDK on Windows:

```powershell
dotnet publish ide/SoftynScript.IDE/SoftynScript.IDE.csproj -c Release -r win-x64 --self-contained true
```

Put the native `ss.exe` beside the IDE or add it to PATH. The IDE can open, save, check and run the current source file.

## Legacy 2.x runtime

The previous Python runtime remains under `src/sbtlang/` during migration. It is retained temporarily for compatibility and is not the target runtime for SoftynScript 3.x.

## VS Code

The existing extension is in `vscode-extension/`. Package it with `npx --yes @vscode/vsce package`.

## Development checks

GitHub Actions builds and tests the native Rust CLI and publishes the WPF IDE as separate Windows artifacts on pushes and pull requests to `main`.
