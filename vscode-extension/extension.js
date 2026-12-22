const vscode = require("vscode");
const fs = require("fs");
const path = require("path");

const TYPES = ["int8", "int16", "int32", "int64", "float32", "float64", "double", "string", "bool", "dict", "void"];
const KEYWORDS = ["let", "fn", "pv", "pb", "if", "else", "while", "return", "break", "continue", "class", "enum", "true", "false"];
const BUILTINS = [
  ["print", "Print a value.", "print(${1:value})"],
  ["len", "Get the length of a value.", "len(${1:value})"],
  ["str", "Convert a value to a string.", "str(${1:value})"],
  ["int", "Convert a value to an integer.", "int(${1:value})"],
  ["float", "Convert a value to a floating-point number.", "float(${1:value})"]
];
const MEMBERS = {
  console: [
    ["to_app", "Desktop application API.", "to_app"],
    ["to_game", "2D game window API.", "to_game"],
    ["println", "Print values followed by a newline.", "println(${1:value})"],
    ["print", "Print without adding a newline.", "print(${1:value})"],
    ["input", "Read a line of text. Returns a string.", "input(${1:prompt})"],
  ],
  string: [
    ["startswith", "Check whether this string begins with a prefix.", "startswith(${1:prefix})"]
  ],
  to_app: [
    ["new", "Create a desktop application window.", "new()"]
  ],
  to_game: [
    ["new", "Create a 2D game window.", "new()"]
  ],
  app: [
    ["title", "Set the application window title.", "title(${1:title})"],
    ["size", "Set the application window size.", "size(${1:width}, ${2:height})"],
    ["label", "Add a text label to the window.", "label(${1:text})"],
    ["button", "Add a button to the window.", "button(${1:text})"],
    ["run", "Show the application window.", "run()"]
  ],
  game: [
    ["size", "Set the game canvas size.", "size(${1:width}, ${2:height})"],
    ["background", "Set the game background color.", "background(${1:color})"],
    ["rect", "Draw a rectangle.", "rect(${1:x}, ${2:y}, ${3:width}, ${4:height}, ${5:color})"],
    ["circle", "Draw a circle.", "circle(${1:x}, ${2:y}, ${3:radius}, ${4:color})"],
    ["text", "Draw text on the game canvas.", "text(${1:x}, ${2:y}, ${3:value})"],
    ["run", "Start the game window.", "run()"]
  ],
  dict: [
    ["get", "Get a value by key, optionally with a default.", "get(${1:key}, ${2:default})"],
    ["set", "Set a key to a value.", "set(${1:key}, ${2:value})"],
    ["remove", "Remove a key.", "remove(${1:key})"],
    ["has", "Check whether a key exists.", "has(${1:key})"],
    ["keys", "Return all dictionary keys.", "keys()"],
    ["values", "Return all dictionary values.", "values()"],
    ["size", "Return the number of entries.", "size()"]
  ],
  math: [
    ["sqrt", "Square root.", "sqrt(${1:number})"], ["pow", "Raise a number to a power.", "pow(${1:base}, ${2:exponent})"],
    ["floor", "Round down.", "floor(${1:number})"], ["ceil", "Round up.", "ceil(${1:number})"],
    ["abs", "Absolute value.", "abs(${1:number})"], ["pi", "The mathematical constant π.", "pi"]
  ],
  langkit: [
    ["create", "Start a language specification.", "create(${1:name}, ${2:.lang})"],
    ["keyword", "Add a keyword.", "keyword(${1:keyword})"], ["type", "Add a type.", "type(${1:typeName})"],
    ["operator", "Add an operator.", "operator(${1:operator})"], ["rule", "Add a token rule.", "rule(${1:name}, ${2:pattern})"],
    ["tokenize", "Tokenize source text.", "tokenize(${1:source})"], ["build", "Build the language specification.", "build()"],
    ["save", "Save the language specification.", "save(${1:path})"]
  ]
};

function item(label, detail, kind, insertText, documentation) {
  const result = new vscode.CompletionItem(label, kind);
  result.detail = detail;
  result.documentation = new vscode.MarkdownString(documentation || detail);
  if (insertText) result.insertText = new vscode.SnippetString(insertText);
  result.sortText = label.toLowerCase();
  return result;
}

function parseDocument(document) {
  const source = document.getText();
  const symbols = { variables: new Map(), functions: new Map(), classes: new Map(), enums: new Map(), parameters: new Map(), classRanges: [] };
  const classRegex = /\bclass\s+([A-Za-z_]\w*)\s*\{/g;
  let m;
  while ((m = classRegex.exec(source))) {
    let depth = 1, end = classRegex.lastIndex;
    while (end < source.length && depth) {
      if (source[end] === "{") depth++;
      else if (source[end] === "}") depth--;
      end++;
    }
    const body = source.slice(classRegex.lastIndex, Math.max(classRegex.lastIndex, end - 1));
    const cls = { name: m[1], fields: new Map(), methods: new Map() };
    const fieldRegex = /\blet\s+(?:(int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|([A-Za-z_]\w*)\s*:\s*(int8|int16|int32|int64|float32|float64|double|string|bool))\b/g;
    let f;
    while ((f = fieldRegex.exec(body))) cls.fields.set(f[2] || f[3], f[1] || f[4]);
    const methodRegex = /\bfn\s+([A-Za-z_]\w*)\s*\(([^)]*)\)/g;
    let method;
    while ((method = methodRegex.exec(body))) cls.methods.set(method[1], method[2]);
    symbols.classes.set(cls.name, cls);
    symbols.classRanges.push({ start: m.index, end, cls });
    classRegex.lastIndex = end;
  }

  const enumRegex = /\benum\s+([A-Za-z_]\w*)\s*\{([^}]*)\}/g;
  while ((m = enumRegex.exec(source))) {
    const values = m[2].split(",").map(v => v.trim()).filter(v => /^[A-Za-z_]\w*$/.test(v));
    symbols.enums.set(m[1], values);
  }

  const variableRegex = /\blet\s+(?:(int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|([A-Za-z_]\w*)\s*:\s*(int8|int16|int32|int64|float32|float64|double|string|bool))\s*=/g;
  while ((m = variableRegex.exec(source))) symbols.variables.set(m[2] || m[3], m[1] || m[4]);
  const objectVariableRegex = /\blet\s+([A-Za-z_]\w*)\s+([A-Za-z_]\w*)\s*=/g;
  while ((m = objectVariableRegex.exec(source))) if (symbols.classes.has(m[1])) symbols.variables.set(m[2], m[1]);
  const apiVariableRegex = /\blet\s+(?:(?:app|game|dict)\s+)?([A-Za-z_]\w*)\s*=\s*(console\.to_app\.new|console\.to_game\.new|\{)/g;
  while ((m = apiVariableRegex.exec(source))) {
    const type = m[2] === "console.to_app.new" ? "app" : m[2] === "console.to_game.new" ? "game" : "dict";
    symbols.variables.set(m[1], type);
  }

  const functionRegex = /\bfn\s+([A-Za-z_]\w*)\s*\(([^)]*)\)/g;
  while ((m = functionRegex.exec(source))) {
    const args = [];
    const paramRegex = /(?:(int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|([A-Za-z_]\w*)\s+(int8|int16|int32|int64|float32|float64|double|string|bool))/g;
    let p;
    while ((p = paramRegex.exec(m[2]))) args.push({ name: p[2] || p[3], type: p[1] || p[4] });
    symbols.functions.set(m[1], args);
    for (const arg of args) symbols.parameters.set(arg.name, arg.type);
  }
  return symbols;
}

function includedLibrarySymbols(document) {
  const functions = [];
  const included = [...document.getText().matchAll(/--include\s+--["']([^"']+)!["']/g)]
    .map(m => m[1]).filter(n => !["math", "langkit"].includes(n));
  for (const folder of vscode.workspace.workspaceFolders || []) {
    const libDir = path.join(folder.uri.fsPath, "libs");
    for (const name of included) {
      const file = path.join(libDir, name + ".ss");
      if (!fs.existsSync(file)) continue;
      const source = fs.readFileSync(file, "utf8");
      const regex = /\bfn\s+([A-Za-z_]\w*)\s*\(([^)]*)\)/g;
      let m;
      while ((m = regex.exec(source))) functions.push(item(m[1], "Function from " + name + ".ss", vscode.CompletionItemKind.Function,
        m[1] + "(" + [...m[2].matchAll(/(?:\b(?:int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|\b([A-Za-z_]\w*)\s+(?:int8|int16|int32|int64|float32|float64|double|string|bool)\b)/g)].map((x,i) => "${"+(i+1)+":"+(x[1]||x[2])+"}").join(", ") + ")"));
    }
  }
  return functions;
}

function activate(context) {
  const completionProvider = vscode.languages.registerCompletionItemProvider(
    { language: "softynscript", scheme: "file" },
    {
      provideCompletionItems(document, position, token, completionContext) {
        const line = document.lineAt(position).text;
        const before = line.slice(0, position.character);
        const symbols = parseDocument(document);
        const wordRange = document.getWordRangeAtPosition(position) || new vscode.Range(position, position);
        const memberMatch = before.match(/\b(this|[A-Za-z_]\w*)\.([A-Za-z_]\w*)?$/);
        if (memberMatch) {
          const receiver = memberMatch[1], prefix = memberMatch[2] || "";
          let members = [];
          if (receiver === "console" || receiver === "math" || receiver === "langkit") members = MEMBERS[receiver] || [];
          else if (symbols.variables.has(receiver) && MEMBERS[symbols.variables.get(receiver)]) members = MEMBERS[symbols.variables.get(receiver)];
          else {
            const offset = document.offsetAt(position);
            const cls = receiver === "this"
              ? (symbols.classRanges.filter(r => r.start < offset && offset < r.end).sort((a,b)=>b.start-a.start)[0] || {}).cls
              : symbols.classes.get(symbols.variables.get(receiver));
            if (cls) members = [
              ...[...cls.fields].map(([name, type]) => [name, "Field: " + type, name]),
              ...[...cls.methods].map(([name, args]) => [name, "Method", name + "(" + [...args.matchAll(/([A-Za-z_]\w*)\s+(?:int8|int16|int32|int64|float32|float64|double|string|bool)/g)].map((a,i)=>"${"+(i+1)+":"+a[1]+"}").join(", ")+")"])
            ];
          }
          return members.filter(x => x[0].toLowerCase().startsWith(prefix.toLowerCase())).map(x => {
            const result = item(x[0], x[1], vscode.CompletionItemKind.Property, x[2]);
            result.range = wordRange;
            return result;
          });
        }

        const includeMatch = before.match(/--include\s+--["']([^"']*)$/);
        if (includeMatch) {
          const names = new Set(["math", "langkit"]);
          for (const folder of vscode.workspace.workspaceFolders || []) {
            const libDir = path.join(folder.uri.fsPath, "libs");
            if (fs.existsSync(libDir)) for (const entry of fs.readdirSync(libDir, {withFileTypes:true}))
              if (entry.isFile() && entry.name.endsWith(".ss")) names.add(entry.name.slice(0,-3));
          }
          const range = new vscode.Range(position.translate(0,-includeMatch[1].length),position);
          return [...names].filter(n=>n.toLowerCase().startsWith(includeMatch[1].toLowerCase())).map(n=>{const x=item(n,"SBT library",vscode.CompletionItemKind.Module,n+"!");x.range=range;return x;});
        }

        const results = [];
        for (const [name, type] of symbols.variables) results.push(item(name, "Variable: " + type, vscode.CompletionItemKind.Variable));
        for (const [name, type] of symbols.parameters) results.push(item(name, "Parameter: " + type, vscode.CompletionItemKind.Variable));
        for (const [name, args] of symbols.functions) {
          const snippet = name + "(" + args.map((a,i)=>"${"+(i+1)+":"+a.name+"}").join(", ") + ")";
          results.push(item(name, "Function", vscode.CompletionItemKind.Function, snippet));
        }
        for (const [name, cls] of symbols.classes) results.push(item(name, "Class", vscode.CompletionItemKind.Class, name));
        for (const [name, values] of symbols.enums) {
          results.push(item(name, "Enum type", vscode.CompletionItemKind.Enum, name));
          for (const value of values) results.push(item(name + "." + value, "Enum value", vscode.CompletionItemKind.EnumMember, name + "." + value));
        }
        for (const keyword of KEYWORDS) results.push(item(keyword, "SBT keyword", vscode.CompletionItemKind.Keyword));
        for (const type of TYPES) results.push(item(type, "SBT type", vscode.CompletionItemKind.Type));
        for (const [name, description, snippet] of BUILTINS) results.push(item(name, "Built-in function", vscode.CompletionItemKind.Function, snippet, description));
        for (const namespace of Object.keys(MEMBERS)) results.push(item(namespace, "SBT namespace", vscode.CompletionItemKind.Module));
        results.push(item("let", "Typed variable declaration", vscode.CompletionItemKind.Snippet,
          "let ${1|int8,int16,int32,int64,float32,float64,double,string,bool|} ${2:name} = ${3:0}"));
        results.push(item("fn", "Private function declaration (default).", vscode.CompletionItemKind.Snippet,
          "pv fn ${1:name}(${2:value int32}) -> ${3:int32} {\n\t$0\n}"));
        results.push(item("pb", "Public function declaration.", vscode.CompletionItemKind.Snippet,
          "pb fn ${1:name}(${2:value int32}) -> ${3:int32} {\n\t$0\n}"));
        results.push(item("class", "Class declaration", vscode.CompletionItemKind.Snippet,
          "class ${1:Player} {\n\tlet string name = \"Player\"\n\n\tfn describe() {\n\t\tconsole.println(this.name)\n\t}\n}"));
        results.push(item("enum", "Enum declaration", vscode.CompletionItemKind.Snippet,
          "enum ${1:Direction} {\n\t${2:North},\n\t${3:South},\n\t${4:East},\n\t${5:West}\n}"));
        return results.map(x => { if (!x.range) x.range = wordRange; return x; });
      }
    }, ".", '"', "'"
  );

  const tokenTypes = ["function", "variable", "parameter", "namespace", "class", "enum"];
  const legend = new vscode.SemanticTokensLegend(tokenTypes, ["declaration"]);
  const semanticProvider = {
    provideDocumentSemanticTokens(document) {
      const source = document.getText(), symbols = parseDocument(document);
      const lines = source.split(/\r?\n/);
      const tokens = [];
      for (let lineNo = 0; lineNo < lines.length; lineNo++) {
        const line = lines[lineNo];
        const declarations = [
          [/\bfn\s+([A-Za-z_]\w*)/g, "function"],
          [/\bclass\s+([A-Za-z_]\w*)/g, "class"],
          [/\benum\s+([A-Za-z_]\w*)/g, "enum"],
          [/\blet\s+(?:(?:int8|int16|int32|int64|float32|float64|double|string|bool)\s+)?([A-Za-z_]\w*)/g, "variable"]
        ];
        for (const [regex, type] of declarations) {
          let match;
          while ((match = regex.exec(line))) {
            const index = match.index + match[0].lastIndexOf(match[1]);
            tokens.push({ line: lineNo, start: index, length: match[1].length, type: tokenTypes.indexOf(type), modifier: 1 });
          }
        }
        const words = /\b[A-Za-z_]\w*\b/g;
        let match;
        while ((match = words.exec(line))) {
          const name = match[0], after = line.slice(words.lastIndex);
          if (symbols.functions.has(name) && /^\s*\(/.test(after) && !/\bfn\s+$/.test(line.slice(0, match.index)))
            tokens.push({ line: lineNo, start: match.index, length: name.length, type: 0, modifier: 0 });
          else if (symbols.variables.has(name) || symbols.parameters.has(name))
            tokens.push({ line: lineNo, start: match.index, length: name.length, type: 1, modifier: 0 });
        }
      }
      tokens.sort((a, b) => a.line - b.line || a.start - b.start || b.modifier - a.modifier);
      const builder = new vscode.SemanticTokensBuilder(legend);
      let previousLine = -1, previousEnd = -1;
      for (const token of tokens) {
        if (token.line === previousLine && token.start < previousEnd) continue;
        builder.push(token.line, token.start, token.length, token.type, token.modifier);
        previousLine = token.line;
        previousEnd = token.start + token.length;
      }
      return builder.build();
    }
  };
  context.subscriptions.push(completionProvider);
  context.subscriptions.push(vscode.languages.registerDocumentSemanticTokensProvider({language:"softynscript",scheme:"file"},semanticProvider,legend));
}
function deactivate() {}
module.exports = { activate, deactivate };
