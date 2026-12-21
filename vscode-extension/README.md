# SBT Lang for VS Code

Syntax highlighting and snippets for `.ss` files.

## Package
Install Node.js, then run from this folder:
```powershell
npx @vscode/vsce package
```
This creates `sbt-lang-1.0.0.vsix`. In VS Code open Extensions → `...` → Install from VSIX.

The extension provides editor colors and snippets. The SBT interpreter is installed separately with SBT-Setup.exe.
