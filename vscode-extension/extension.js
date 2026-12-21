const vscode = require("vscode");

const TYPES = ["int8", "int16", "int32", "int64", "float32", "float64", "string", "bool", "void"];
const KEYWORDS = ["tolet", "fn", "if", "else", "while", "return", "break", "continue"];
const CONSOLE_MEMBERS = [
  ["println", "Print values followed by a newline.", "console.println(${1:value})"],
];
const MATH_MEMBERS = [
  ["sqrt", "Return the square root of a number.", "math.sqrt(${1:number})"],
  ["pow", "Raise a number to a power.", "math.pow(${1:base}, ${2:exponent})"],
  ["floor", "Round a number down.", "math.floor(${1:number})"],
  ["ceil", "Round a number up.", "math.ceil(${1:number})"],
  ["abs", "Return the absolute value.", "math.abs(${1:number})"],
  ["pi", "The mathematical constant π.", "math.pi"],
];
const BUILTINS = [
  ["print", "Print values using the runtime print function.", "print(${1:value})"],
  ["len", "Get the length of a value.", "len(${1:value})"],
  ["str", "Convert a value to a string.", "str(${1:value})"],
  ["int", "Convert a value to an integer.", "int(${1:value})"],
  ["float", "Convert a value to a floating-point number.", "float(${1:value})"],
];

function item(label, detail, kind, insertText, documentation) {
  const result = new vscode.CompletionItem(label, kind);
  result.detail = detail;
  result.documentation = new vscode.MarkdownString(documentation || detail);
  if (insertText) result.insertText = new vscode.SnippetString(insertText);
  return result;
}

function activate(context) {
  const provider = vscode.languages.registerCompletionItemProvider(
    { language: "sbt", scheme: "file" },
    {
      provideCompletionItems(document, position) {
        const line = document.lineAt(position).text;
        const before = line.slice(0, position.character);
        const memberMatch = before.match(/\b(console|math)\.([A-Za-z_]*)$/);

        if (memberMatch) {
          const namespace = memberMatch[1];
          const prefix = memberMatch[2].toLowerCase();
          const members = namespace === "console" ? CONSOLE_MEMBERS : MATH_MEMBERS;
          return members
            .filter(([name]) => name.startsWith(prefix))
            .map(([name, description, snippet]) =>
              item(name, namespace + " member", vscode.CompletionItemKind.Method, snippet, description)
            );
        }

        const settings = vscode.workspace.getConfiguration("sbt");
        const results = [];
        for (const word of KEYWORDS) {
          results.push(item(word, "SBT keyword", vscode.CompletionItemKind.Keyword));
        }
        for (const type of TYPES) {
          results.push(item(type, "SBT type", vscode.CompletionItemKind.Type));
        }
        if (settings.get("completion.showBuiltins", true)) {
          for (const [name, description, snippet] of BUILTINS) {
            results.push(item(name, "Built-in function", vscode.CompletionItemKind.Function, snippet, description));
          }
        }
        results.push(item("console", "Console namespace", vscode.CompletionItemKind.Module, "console"));
        results.push(item("math", "Math namespace", vscode.CompletionItemKind.Module, "math"));
        results.push(item("main", "Create the program entry point", vscode.CompletionItemKind.Snippet,
          "fn main() {\n\t$0\n}\n\nmain()"));
        results.push(item("tolet", "Declare a typed variable", vscode.CompletionItemKind.Snippet,
          "tolet ${1:name} ${2|int8,int16,int32,int64,float32,float64,string,bool|} = ${3:value}"));
        results.push(item("fn", "Declare a function", vscode.CompletionItemKind.Snippet,
          "fn ${1:name}(${2:param int32}) -> ${3:int32} {\n\treturn ${4:param}\n}"));
        return results;
      }
    },
    "."
  );
  context.subscriptions.push(provider);
}

function deactivate() {}

module.exports = { activate, deactivate };
