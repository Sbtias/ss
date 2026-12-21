const vscode = require("vscode");
const fs = require("fs");
const path = require("path");

const TYPES = ["int8", "int16", "int32", "int64", "float32", "float64", "double", "string", "bool", "void"];
const KEYWORDS = ["let", "fn", "if", "else", "while", "return", "break", "continue", "class", "enum"];
const BUILTINS = [
  ["print", "Print values.", "print(${1:value})"],
  ["len", "Get the length of a value.", "len(${1:value})"],
  ["str", "Convert a value to a string.", "str(${1:value})"],
  ["int", "Convert a value to an integer.", "int(${1:value})"],
  ["float", "Convert a value to a floating-point number.", "float(${1:value})"]
];
const MEMBERS = {
  console: [
    ["println", "Print values followed by a newline.", "println(${1:value})"],
    ["print", "Print without adding a newline.", "print(${1:value})"],
    ["input", "Read a line of text from the user. Returns a string.", "input(${1:prompt})"],
    ["startswith", "Check whether a string begins with a prefix. Returns true or false.", "startswith(${1:text}, ${2:prefix})"]
  ],
  math: [
    ["sqrt", "Square root.", "sqrt(${1:number})"],
    ["pow", "Raise a number to a power.", "pow(${1:base}, ${2:exponent})"],
    ["floor", "Round down.", "floor(${1:number})"],
    ["ceil", "Round up.", "ceil(${1:number})"],
    ["abs", "Absolute value.", "abs(${1:number})"],
    ["pi", "The mathematical constant π.", "pi"]
  ],
  langkit: [
    ["create", "Start a new language specification.", "create(${1:name}, ${2:.lang})"],
    ["keyword", "Add a language keyword.", "keyword(${1:keyword})"],
    ["type", "Add a language type.", "type(${1:typeName})"],
    ["operator", "Add a language operator.", "operator(${1:operator})"],
    ["rule", "Add a named regular-expression token rule.", "rule(${1:name}, ${2:pattern})"],
    ["tokenize", "Tokenize source text using the language rules.", "tokenize(${1:source})"],
    ["build", "Return the language specification as JSON.", "build()"],
    ["save", "Save the language specification to a JSON file.", "save(${1:path})"]
  ]
};

function makeItem(label, detail, kind, snippet, documentation) {
  const result = new vscode.CompletionItem(label, kind);
  result.detail = detail;
  result.documentation = new vscode.MarkdownString(documentation || detail);
  result.filterText = label;
  if (snippet) result.insertText = new vscode.SnippetString(snippet);
  return result;
}

function activate(context) {
  const completionProvider = vscode.languages.registerCompletionItemProvider(
    { language: "sbt", scheme: "file" },
    {
      provideCompletionItems(document, position, token, completionContext) {
        const line = document.lineAt(position).text;
        const before = line.slice(0, position.character);
        const memberMatch = before.match(/\b(console|math)\.([A-Za-z_]*)$/);

        // Dot-triggered suggestions are only offered for known namespaces.
        if (completionContext.triggerKind === vscode.CompletionTriggerKind.TriggerCharacter) {
          const isInclude = before.includes("--include") && /--["'][^"']*$/.test(before);
          if (!memberMatch && !isInclude) return [];
        }

        if (memberMatch) {
          const namespace = memberMatch[1];
          const prefix = memberMatch[2].toLowerCase();
          const start = position.translate(0, -prefix.length);
          const replaceRange = new vscode.Range(start, position);
          return MEMBERS[namespace]
            .filter(([name]) => name.startsWith(prefix))
            .map(([name, description, snippet]) => {
              const result = makeItem(name, namespace + " member", vscode.CompletionItemKind.Method, snippet, description);
              result.range = replaceRange;
              result.sortText = "0_" + name;
              return result;
            });
        }

        // Complete built-in and workspace libraries after an include directive.
        const includeMatch = before.match(/--include\s+--["']([^"']*)$/);
        if (includeMatch) {
          const prefix = includeMatch[1].toLowerCase();
          const names = new Set(["math", "langkit"]);
          for (const folder of vscode.workspace.workspaceFolders || []) {
            const libDir = path.join(folder.uri.fsPath, "libs");
            if (!fs.existsSync(libDir)) continue;
            for (const entry of fs.readdirSync(libDir, { withFileTypes: true })) {
              if (entry.isFile() && entry.name.endsWith(".ss")) names.add(entry.name.slice(0, -3));
            }
          }
          const range = new vscode.Range(position.translate(0, -includeMatch[1].length), position);
          return [...names].filter(name => name.toLowerCase().startsWith(prefix)).sort().map(name => {
            const item = makeItem(name, "SBT library", vscode.CompletionItemKind.Module, name + "!");
            item.range = range;
            return item;
          });
        }

        // Suggest functions declared in libraries included by this document.
        const included = [...document.getText().matchAll(/--include\s+--["']([^"']+)!["']/g)]
          .map(match => match[1]).filter(name => !["math", "langkit"].includes(name));
        const libraryFunctions = [];
        for (const folder of vscode.workspace.workspaceFolders || []) {
          const libDir = path.join(folder.uri.fsPath, "libs");
          for (const name of included) {
            const file = path.join(libDir, name + ".ss");
            if (!fs.existsSync(file)) continue;
            const source = fs.readFileSync(file, "utf8");
            for (const match of source.matchAll(/\bfn\s+([A-Za-z_]\w*)\s*\(([^)]*)\)/g)) {
              const args = [...match[2].matchAll(/(?:\b(?:int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|\b([A-Za-z_]\w*)\s+(?:int8|int16|int32|int64|float32|float64|double|string|bool)\b)/g)].map(x => x[1] || x[2]);
              const snippet = match[1] + "(" + args.map((arg, i) => "${" + (i + 1) + ":" + arg + "}").join(", ") + ")";
              libraryFunctions.push(makeItem(match[1], "Function from " + name + ".ss", vscode.CompletionItemKind.Function, snippet));
            }
          }
        }
        if (libraryFunctions.length) {
          const word = document.getWordRangeAtPosition(position);
          for (const item of libraryFunctions) item.range = word || new vscode.Range(position, position);
          return libraryFunctions;
        }

        // General completions appear on explicit Ctrl+Space, not on every keystroke.
        const word = document.getWordRangeAtPosition(position);
        const replaceRange = word || new vscode.Range(position, position);
        const results = [];
        for (const keyword of KEYWORDS) {
          const result = makeItem(keyword, "SBT keyword", vscode.CompletionItemKind.Keyword);
          result.range = replaceRange;
          results.push(result);
        }
        for (const type of TYPES) {
          const result = makeItem(type, "SBT type", vscode.CompletionItemKind.Type);
          result.range = replaceRange;
          results.push(result);
        }
        for (const [name, description, snippet] of BUILTINS) {
          const result = makeItem(name, "Built-in function", vscode.CompletionItemKind.Function, snippet, description);
          result.range = replaceRange;
          results.push(result);
        }
        for (const namespace of Object.keys(MEMBERS)) {
          const result = makeItem(namespace, "SBT namespace", vscode.CompletionItemKind.Module);
          result.range = replaceRange;
          results.push(result);
        }
        const fn = makeItem("fn", "Function declaration", vscode.CompletionItemKind.Snippet,
          "fn ${1:name}(${2:param} ${3|int8,int16,int32,int64,float32,float64,double,string,bool|}) -> ${4:int32} {\n\t$0\n}");
        fn.range = replaceRange;
        results.push(fn);
        const variable = makeItem("let", "Typed variable declaration", vscode.CompletionItemKind.Snippet,
          "let ${2|int8,int16,int32,int64,float32,float64,double,string,bool|} ${1:name} = ${3:value}");
        variable.range = replaceRange;
        results.push(variable);
        const classSnippet = makeItem("class", "Class declaration", vscode.CompletionItemKind.Snippet,
          "class ${1:Name} {\\n\\tlet string name = \"\"\\n\\t$0\\n}");
        classSnippet.range = replaceRange;
        results.push(classSnippet);
        const enumSnippet = makeItem("enum", "Enum declaration", vscode.CompletionItemKind.Snippet,
          "enum ${1:Name} {\\n\\t${2:First},\\n\\t${3:Second}\\n}");
        enumSnippet.range = replaceRange;
        results.push(enumSnippet);
        return results;
      }
    },
    ".", '"', "'"
  );

  const tokenTypes = ["function", "variable", "parameter", "namespace"];
  const tokenModifiers = ["declaration", "readonly"];
  const legend = new vscode.SemanticTokensLegend(tokenTypes, tokenModifiers);

  const semanticProvider = {
    provideDocumentSemanticTokens(document) {
      const source = document.getText();
      const declaredVariables = new Set();
      const declaredFunctions = new Set();
      const parameters = new Set();
      const declarationRegex = /\blet\s+(?:(?:int8|int16|int32|int64|float32|float64|double|string|bool)\s+)?([A-Za-z_]\w*)/g;
      const functionRegex = /\bfn\s+([A-Za-z_]\w*)\s*\(([^)]*)\)/g;
      let match;
      while ((match = declarationRegex.exec(source))) declaredVariables.add(match[1]);
      while ((match = functionRegex.exec(source))) {
        declaredFunctions.add(match[1]);
        const params = match[2].matchAll(/(?:\b(int8|int16|int32|int64|float32|float64|double|string|bool)\s+([A-Za-z_]\w*)|\b([A-Za-z_]\w*)\s+(int8|int16|int32|int64|float32|float64|double|string|bool)\b)/g);
        for (const p of params) parameters.add(p[2] || p[3]);
      }

      const builder = new vscode.SemanticTokensBuilder(legend);
      const lines = source.split(/\r?\n/);
      let inBlockComment = false;
      for (let lineNo = 0; lineNo < lines.length; lineNo++) {
        const line = lines[lineNo];
        let i = 0;
        while (i < line.length) {
          if (inBlockComment) {
            const end = line.indexOf("*/", i);
            if (end < 0) break;
            inBlockComment = false;
            i = end + 2;
            continue;
          }
          if (line.startsWith("/*", i)) { inBlockComment = true; i += 2; continue; }
          if (line.startsWith("//", i)) break;
          if (line[i] === '"') {
            i++;
            while (i < line.length) {
              if (line[i] === "\\") { i += 2; continue; }
              if (line[i] === '"') { i++; break; }
              i++;
            }
            continue;
          }
          if (/[A-Za-z_]/.test(line[i])) {
            const start = i++;
            while (i < line.length && /[A-Za-z0-9_]/.test(line[i])) i++;
            const word = line.slice(start, i);
            const before = line.slice(0, start);
            const after = line.slice(i);
            let type = null;
            let modifiers = 0;
            if (declaredFunctions.has(word) && /\bfn\s+$/.test(before)) { type = "function"; modifiers = 1; }
            else if (parameters.has(word) && /\bfn\b/.test(before) && /\b(?:int8|int16|int32|int64|float32|float64|double|string|bool)\b/.test(after)) { type = "parameter"; modifiers = 1; }
            else if (declaredVariables.has(word) && /\blet\s+$/.test(before)) { type = "variable"; modifiers = 1; }
            else if (/^(console|math)$/.test(word) && /^\s*\./.test(after)) { type = "namespace"; }
            else if (declaredFunctions.has(word) && /^\s*\(/.test(after)) { type = "function"; }
            else if (declaredVariables.has(word)) { type = "variable"; }
            if (type) builder.push(lineNo, start, word.length, tokenTypes.indexOf(type), modifiers);
            continue;
          }
          i++;
        }
      }
      return builder.build();
    }
  };
  context.subscriptions.push(completionProvider);
  context.subscriptions.push(vscode.languages.registerDocumentSemanticTokensProvider(
    { language: "sbt", scheme: "file" }, semanticProvider, legend
  ));
}

function deactivate() {}
module.exports = { activate, deactivate };
