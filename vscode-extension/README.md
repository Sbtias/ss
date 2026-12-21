# SoftynScript for Visual Studio Code

## Version 1.4.1

- Expanded syntax colors for declarations, function names, parameters, variables, types, built-ins, namespaces, calls, strings, numbers, operators and comments.
- Semantic highlighting colors user-declared functions, variables and parameters throughout the document.
- Contextual completion after `console.` and `math.` only inserts the member name and its arguments, never the namespace twice.
- General keyword/type/built-in suggestions are available with **Ctrl+Space**, rather than interrupting ordinary typing.
- Includes the SoftynScript Dark theme.

## Namespace completions

- `console.` → `println(value)`
- `math.` → `sqrt(number)`, `pow(base, exponent)`, `floor(number)`, `ceil(number)`, `abs(number)`, `pi`

## Install

Install the VSIX using Extensions → `...` → **Install from VSIX...**. Select **SoftynScript Dark** with `Ctrl+K`, then `Ctrl+T`.


## Library IntelliSense

Type `--include --"` to discover built-in libraries (`math`, `langkit`) and `.ss` files inside the workspace `libs/` folder. Functions declared in included project libraries are also offered as completions.

## Building languages with `langkit`

Include the library with:

```ss
--include --"langkit!"

langkit.create("Nova", ".nv")
langkit.keyword("let")
langkit.keyword("fn")
langkit.type("number")
langkit.operator("+")
langkit.rule("identifier", "[A-Za-z_][A-Za-z0-9_]*")
langkit.save("Nova.language.json")
```

`langkit.tokenize(source)` runs a simple lexer using the declared rules and returns JSON tokens. `langkit.build()` returns the JSON specification as a string. `langkit.save(path)` writes it to a file.
