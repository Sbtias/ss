# SBT Lang for Visual Studio Code

## Version 1.4.1

- Expanded syntax colors for declarations, function names, parameters, variables, types, built-ins, namespaces, calls, strings, numbers, operators and comments.
- Semantic highlighting colors user-declared functions, variables and parameters throughout the document.
- Contextual completion after `console.` and `math.` only inserts the member name and its arguments, never the namespace twice.
- General keyword/type/built-in suggestions are available with **Ctrl+Space**, rather than interrupting ordinary typing.
- Includes the SBT Dark theme.

## Namespace completions

- `console.` → `println(value)`
- `math.` → `sqrt(number)`, `pow(base, exponent)`, `floor(number)`, `ceil(number)`, `abs(number)`, `pi`

## Install

Install the VSIX using Extensions → `...` → **Install from VSIX...**. Select **SBT Dark** with `Ctrl+K`, then `Ctrl+T`.
