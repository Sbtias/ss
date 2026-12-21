# SBT Lang for VS Code

Official language support for **SBT Lang** source files (.ss).

## Features

- Syntax highlighting for keywords, types, functions, built-ins, numbers, strings, comments and imports.
- Snippets for variables, functions, main, conditions, loops, printing and library imports.
- Automatic closing and surrounding pairs for brackets and quotes.
- Indentation and code folding configuration.
- No extra runtime or extension dependencies.

## Install the VSIX

1. Download the sbt-lang-1.1.0.vsix artifact from the latest successful Build Windows installer workflow in GitHub Actions.
2. Open VS Code.
3. Open Extensions with Ctrl+Shift+X.
4. Open the ... menu and choose Install from VSIX...
5. Select the downloaded .vsix file.
6. Reopen any .ss file.

You can also package it locally from this folder using `npx --yes @vscode/vsce package`.

The SBT interpreter is installed separately. This extension provides editor language support; it does not install the interpreter or add an LSP server.
