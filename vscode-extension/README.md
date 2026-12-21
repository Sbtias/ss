# SBT Lang for Visual Studio Code

Language support for **SBT Lang** source files (`.ss`).

## Features

- Syntax highlighting for keywords, declarations, functions, parameters, types, strings, escapes, numbers, booleans, operators, namespaces and comments.
- Included **SBT Dark** color theme.
- Snippets for program entry points, typed variables, functions, conditionals, loops, output, imports and math.
- Automatic closing and surrounding of brackets and quotes.
- Indentation and code folding support.

## Install

1. Open Extensions in VS Code (`Ctrl+Shift+X`).
2. Open the Extensions menu (`...`).
3. Select **Install from VSIX...** and choose the package.
4. Open an `.ss` file.
5. To use the included colors, open Color Theme with `Ctrl+K`, then `Ctrl+T`, and select **SBT Dark**.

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

This extension provides editor language configuration, TextMate syntax highlighting, snippets and a color theme. It does not currently provide a language server, semantic diagnostics, autocomplete from project symbols, or debugging integration.
