use "langkit";

langkit.create("Nova", ".nv");
langkit.keyword("let");
langkit.keyword("fn");
langkit.keyword("return");
langkit.type("number");
langkit.type("text");
langkit.operator("+");
langkit.operator("==");
langkit.rule("identifier", "[A-Za-z_][A-Za-z0-9_]*");
langkit.rule("integer", "[0-9]+");
langkit.save("Nova.language.json");
console.println(langkit.tokenize("let value + 42"));
console.println("Language specification generated.");
