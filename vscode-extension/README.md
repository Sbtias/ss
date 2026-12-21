# SBT Lang for Visual Studio Code

Language support for **SBT Lang** source files (`.ss`).

## Features

- Rich syntax highlighting for keywords, types, variables, parameters, functions, namespaces, member names, strings, numbers, operators, constants and comments.
- Included **SBT Dark** theme with editor, bracket, suggestion and hover colors.
- Context-aware IntelliSense: type `console.` or `math.` to see the members supported by the current SBT runtime.
- General completions for keywords, types, built-ins and common SBT code templates.
- Snippets, automatic bracket/quote closing, indentation and code folding.

## Contextual completions

- `console.`: `println`
- `math.`: `sqrt`, `pow`, `floor`, `ceil`, `abs`, `pi`
- Global built-ins: `print`, `len`, `str`, `int`, `float`

The completion list follows the runtime members currently implemented in this repository. It does not invent methods that the runtime cannot execute.

## Install

1. Open Extensions in VS Code (`Ctrl+Shift+X`).
2. Open the Extensions menu (`...`).
3. Select **Install from VSIX...** and choose the package.
4. Open an `.ss` file and type `console.` or `math.`.
5. To use the included colors, press `Ctrl+K`, then `Ctrl+T`, and select **SBT Dark**.

## Example

```sbt
fn greet(name string) {
    console.println("Hello, " + name)
}

fn main() {
    tolet count int32 = 3
    tolet title string = "SBT Lang"

    if count > 0 {
        greet(title)
    }
}

main()
```

## Notes

This release adds a lightweight VS Code CompletionItemProvider. It provides built-in and namespace completions, but it is not yet a full language server: project-wide symbol discovery, semantic diagnostics, signature help and debugging integration are not included.
