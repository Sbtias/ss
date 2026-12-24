from __future__ import annotations

import io
import json
import re
import tkinter as tk
from contextlib import redirect_stdout
from pathlib import Path
from tkinter import filedialog, messagebox, ttk

from .runtime import Interpreter, Parser, SBTError, compile_source, load_source, run_bytecode

KEYWORDS = ["let", "fn", "pv", "pb", "if", "else", "while", "return", "class", "enum", "use", "true", "false"]
TYPES = ["int8", "int16", "int32", "int64", "float32", "float64", "double", "string", "bool", "dict", "void"]
BUILTINS = ["console", "math", "langkit", "print", "len", "str", "int", "float"]
MEMBERS = {
    "console": ["println", "print", "input", "to_app", "to_game"],
    "math": ["sqrt", "pow", "floor", "ceil", "abs", "pi"],
    "langkit": ["create", "keyword", "type", "operator", "rule", "tokenize", "build", "save"],
    "string": ["startswith"],
    "dict": ["get", "set", "remove", "has", "keys", "values", "size"],
    "app": ["title", "size", "label", "button", "run"],
    "game": ["size", "background", "rect", "circle", "text", "run"],
}

class SoftynScriptIDE:
    def __init__(self, root):
        self.root = root
        self.path = None
        self.dirty = False
        self.completion = None
        self.completion_list = None
        self._highlight_job = None
        self.root.title("SoftynScript IDE")
        self.root.geometry("1180x760")
        self.root.minsize(820, 540)
        self._build_menu()
        self._build_toolbar()
        self._build_editor()
        self._build_output()
        self._build_status()
        self.root.protocol("WM_DELETE_WINDOW", self.close)
        self.new_file()
        self.editor.bind("<KeyRelease>", self._on_key_release)
        self.editor.bind("<Control-space>", self.show_completion)
        self.editor.bind("<Control-s>", self.save)
        self.editor.bind("<Control-o>", self.open_file)
        self.editor.bind("<Control-n>", self.new_file)
        self.editor.bind("<F5>", self.run_file)
        self.editor.bind("<Control-Shift-b>", self.compile_file)
        self.editor.bind("<Tab>", self._tab_key)
        self.editor.bind("<Return>", self._enter_key)

    def _build_menu(self):
        menu = tk.Menu(self.root)
        file_menu = tk.Menu(menu, tearoff=False)
        file_menu.add_command(label="New", accelerator="Ctrl+N", command=self.new_file)
        file_menu.add_command(label="Open...", accelerator="Ctrl+O", command=self.open_file)
        file_menu.add_command(label="Save", accelerator="Ctrl+S", command=self.save)
        file_menu.add_command(label="Save As...", command=self.save_as)
        file_menu.add_separator()
        file_menu.add_command(label="Exit", command=self.close)
        menu.add_cascade(label="File", menu=file_menu)
        build_menu = tk.Menu(menu, tearoff=False)
        build_menu.add_command(label="Run", accelerator="F5", command=self.run_file)
        build_menu.add_command(label="Check syntax", command=self.check_file)
        build_menu.add_command(label="Compile to .sbc", accelerator="Ctrl+Shift+B", command=self.compile_file)
        build_menu.add_command(label="Run bytecode...", command=self.run_bytecode_file)
        menu.add_cascade(label="Build", menu=build_menu)
        help_menu = tk.Menu(menu, tearoff=False)
        help_menu.add_command(label="SoftynScript syntax", command=self.show_help)
        help_menu.add_command(label="About", command=lambda: messagebox.showinfo("About", "SoftynScript IDE\nEditor, autocomplete, interpreter and bytecode compiler."))
        menu.add_cascade(label="Help", menu=help_menu)
        self.root.config(menu=menu)

    def _build_toolbar(self):
        bar = ttk.Frame(self.root, padding=(8, 6))
        bar.pack(fill="x")
        ttk.Button(bar, text="New", command=self.new_file).pack(side="left", padx=2)
        ttk.Button(bar, text="Open", command=self.open_file).pack(side="left", padx=2)
        ttk.Button(bar, text="Save", command=self.save).pack(side="left", padx=2)
        ttk.Separator(bar, orient="vertical").pack(side="left", fill="y", padx=7)
        ttk.Button(bar, text="▶ Run  F5", command=self.run_file).pack(side="left", padx=2)
        ttk.Button(bar, text="✓ Check", command=self.check_file).pack(side="left", padx=2)
        ttk.Button(bar, text="⚙ Compile", command=self.compile_file).pack(side="left", padx=2)
        ttk.Button(bar, text="Run .sbc", command=self.run_bytecode_file).pack(side="left", padx=2)
        ttk.Button(bar, text="Autocomplete  Ctrl+Space", command=self.show_completion).pack(side="right", padx=2)

    def _build_editor(self):
        body = ttk.Panedwindow(self.root, orient="vertical")
        body.pack(fill="both", expand=True, padx=8, pady=(0, 6))
        editor_frame = ttk.Frame(body)
        self.editor = tk.Text(editor_frame, wrap="none", undo=True, font=("Consolas", 12),
                              background="#17191f", foreground="#e5e7eb", insertbackground="white",
                              selectbackground="#34445c", padx=10, pady=8, tabs=("4c",))
        ybar = ttk.Scrollbar(editor_frame, orient="vertical", command=self.editor.yview)
        xbar = ttk.Scrollbar(editor_frame, orient="horizontal", command=self.editor.xview)
        self.editor.configure(yscrollcommand=ybar.set, xscrollcommand=xbar.set)
        self.editor.grid(row=0, column=0, sticky="nsew")
        ybar.grid(row=0, column=1, sticky="ns")
        xbar.grid(row=1, column=0, sticky="ew")
        editor_frame.rowconfigure(0, weight=1)
        editor_frame.columnconfigure(0, weight=1)
        body.add(editor_frame, weight=4)
        self.editor.tag_configure("keyword", foreground="#c792ea")
        self.editor.tag_configure("type", foreground="#82aaff")
        self.editor.tag_configure("string", foreground="#c3e88d")
        self.editor.tag_configure("comment", foreground="#697386")
        self.editor.tag_configure("number", foreground="#f78c6c")
        self.editor.tag_configure("function", foreground="#ffcb6b")
        self.editor.bind("<<Modified>>", self._modified)

    def _build_output(self):
        frame = ttk.LabelFrame(self.root, text="Output / Diagnostics", padding=5)
        self.output = tk.Text(frame, height=9, wrap="word", state="disabled", font=("Consolas", 10),
                              background="#101216", foreground="#d1d5db", padx=8, pady=6)
        self.output.pack(fill="both", expand=True)
        self.output.tag_configure("error", foreground="#ff6b6b")
        self.output.tag_configure("success", foreground="#9bdc9b")
        self.output.tag_configure("info", foreground="#82aaff")
        body = self.root.winfo_children()[1]
        body.add(frame, weight=1)

    def _build_status(self):
        self.status = tk.StringVar(value="Ready")
        ttk.Label(self.root, textvariable=self.status, anchor="w", padding=(8, 4)).pack(fill="x")

    def _modified(self, _event=None):
        if self.editor.edit_modified():
            self.dirty = True
            self._set_title()
            self.editor.edit_modified(False)

    def _set_title(self):
        name = self.path.name if self.path else "Untitled.ss"
        self.root.title(("● " if self.dirty else "") + name + " - SoftynScript IDE")

    def _confirm_discard(self):
        if not self.dirty:
            return True
        answer = messagebox.askyesnocancel("Unsaved changes", "Save changes before continuing?")
        if answer is None:
            return False
        if answer:
            return self.save()
        return True

    def new_file(self, _event=None):
        if not self._confirm_discard():
            return "break"
        self.editor.delete("1.0", "end")
        self.editor.insert("1.0", 'use "math";\n\nfn main() {\n    console.println(math.sqrt(81));\n}\n\nmain();\n')
        self.editor.edit_modified(False)
        self.path = None
        self.dirty = False
        self._set_title()
        self._write_output("New SoftynScript file. Save it before running.", "info")
        self._highlight()
        return "break"

    def open_file(self, _event=None):
        if not self._confirm_discard():
            return "break"
        filename = filedialog.askopenfilename(filetypes=[("SoftynScript", "*.ss"), ("All files", "*.*")])
        if not filename:
            return "break"
        self.path = Path(filename)
        self.editor.delete("1.0", "end")
        self.editor.insert("1.0", self.path.read_text(encoding="utf-8"))
        self.editor.edit_modified(False)
        self.dirty = False
        self._set_title()
        self.status.set("Opened " + str(self.path))
        self._highlight()
        return "break"

    def save(self, _event=None):
        if self.path is None:
            return self.save_as()
        try:
            self.path.write_text(self.editor.get("1.0", "end-1c"), encoding="utf-8")
            self.dirty = False
            self._set_title()
            self.status.set("Saved " + str(self.path))
            return True
        except OSError as exc:
            messagebox.showerror("Save failed", str(exc))
            return False

    def save_as(self):
        filename = filedialog.asksaveasfilename(defaultextension=".ss", filetypes=[("SoftynScript", "*.ss")])
        if not filename:
            return False
        self.path = Path(filename)
        return self.save()

    def _source_path(self):
        if not self.save():
            return None
        if self.path is None:
            return None
        return self.path

    def _write_output(self, text, tag=None, clear=True):
        self.output.configure(state="normal")
        if clear:
            self.output.delete("1.0", "end")
        self.output.insert("end", str(text) + "\n", tag or ())
        self.output.configure(state="disabled")
        self.output.see("end")

    def _load_program(self):
        path = self._source_path()
        if path is None:
            return None
        return path, load_source(path)

    def check_file(self):
        try:
            loaded = self._load_program()
            if loaded is None:
                return
            _, source = loaded
            Parser(source).parse()
            self._write_output("✓ Syntax OK", "success")
            self.status.set("No syntax errors")
        except Exception as exc:
            self._write_output("✗ " + str(exc), "error")
            self.status.set("Check failed")

    def run_file(self, _event=None):
        try:
            loaded = self._load_program()
            if loaded is None:
                return "break"
            _, source = loaded
            tree = Parser(source).parse()
            stream = io.StringIO()
            with redirect_stdout(stream):
                Interpreter().run(tree)
            output = stream.getvalue()
            self._write_output(output if output else "Program finished without console output.", "success")
            self.status.set("Program finished")
        except Exception as exc:
            self._write_output("Runtime error: " + str(exc), "error")
            self.status.set("Runtime error")
        return "break"

    def compile_file(self, _event=None):
        try:
            loaded = self._load_program()
            if loaded is None:
                return "break"
            path, source = loaded
            data = compile_source(source)
            output = path.with_suffix(".sbc")
            output.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
            self._write_output("✓ Compiled bytecode: " + str(output), "success")
            self.status.set("Compilation successful")
        except Exception as exc:
            self._write_output("Compile error: " + str(exc), "error")
            self.status.set("Compilation failed")
        return "break"

    def run_bytecode_file(self):
        filename = filedialog.askopenfilename(filetypes=[("SoftynScript bytecode", "*.sbc"), ("All files", "*.*")])
        if not filename:
            return
        try:
            stream = io.StringIO()
            with redirect_stdout(stream):
                run_bytecode(filename)
            self._write_output(stream.getvalue() or "Bytecode finished without console output.", "success")
            self.status.set("Bytecode executed")
        except Exception as exc:
            self._write_output("Bytecode error: " + str(exc), "error")
            self.status.set("Bytecode execution failed")

    def show_help(self):
        messagebox.showinfo("SoftynScript quick reference",
            'Imports: use "math";\nStatements end with ;\n\n'
            'let int32 score = 10;\nlet dict player = {"name": "Alex"};\n'
            'player.score = 20;\n\n'
            'pv fn private_task() { console.println("private"); }\n'
            'pb fn public_task() { console.println("public"); }\n\n'
            'if score > 5 { console.println(score); }\n'
            'while score > 0 { score = score - 1; }\n\n'
            'Build: Run (F5), Check, Compile (.sbc), Run .sbc.')

    def _on_key_release(self, event):
        if event.keysym in ("Shift_L", "Shift_R", "Control_L", "Control_R", "Alt_L", "Alt_R"):
            return
        self._schedule_highlight()
        if event.char == ".":
            self.root.after(80, self.show_completion)

    def _schedule_highlight(self):
        if self._highlight_job:
            self.root.after_cancel(self._highlight_job)
        self._highlight_job = self.root.after(180, self._highlight)

    def _highlight(self):
        self._highlight_job = None
        source = self.editor.get("1.0", "end-1c")
        for tag in ("keyword", "type", "string", "comment", "number", "function"):
            self.editor.tag_remove(tag, "1.0", "end")
        patterns = [
            ("comment", r"//[^\n]*|/\*[\s\S]*?\*/"),
            ("string", r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\''),
            ("number", r"\b\d+(?:\.\d+)?\b"),
            ("keyword", r"\b(?:" + "|".join(KEYWORDS) + r")\b"),
            ("type", r"\b(?:" + "|".join(TYPES) + r")\b"),
            ("function", r"\b[A-Za-z_]\w*(?=\s*\()"),
        ]
        for tag, pattern in patterns:
            for match in re.finditer(pattern, source):
                start = "1.0+" + str(match.start()) + "c"
                end = "1.0+" + str(match.end()) + "c"
                self.editor.tag_add(tag, start, end)
        self.editor.tag_raise("comment")
        self.editor.tag_raise("string")

    def _prefix(self):
        cursor = self.editor.index("insert")
        line_start = self.editor.index("insert linestart")
        before = self.editor.get(line_start, cursor)
        match = re.search(r"[A-Za-z_]\w*$", before)
        return match.group(0) if match else ""

    def _suggestions(self):
        source = self.editor.get("1.0", "end-1c")
        words = set(KEYWORDS + TYPES + BUILTINS)
        words.update(re.findall(r"\bfn\s+([A-Za-z_]\w*)", source))
        words.update(re.findall(r"\blet\s+(?:\w+\s+)?([A-Za-z_]\w*)\s*(?:=|:)", source))
        before = self.editor.get("insert linestart", "insert")
        use_match = re.search(r'\buse\s+["\']([^"\']*)$', before)
        if use_match:
            names = {"math", "langkit"}
            if self.path:
                lib_dir = self.path.parent / "libs"
                if lib_dir.exists():
                    names.update(p.stem for p in lib_dir.glob("*.ss"))
            return sorted(n for n in names if n.lower().startswith(use_match.group(1).lower()))
        member = re.search(r"\b(console|math|langkit|app|game|dict|string)\.([A-Za-z_]\w*)?$", before)
        if member:
            words = set(MEMBERS.get(member.group(1), []))
        else:
            if re.search(r"\blet\s+(?:app\s+)?[A-Za-z_]\w*\s*=\s*console\.to_app\.new", source):
                words.update(MEMBERS["app"])
            if re.search(r"\blet\s+(?:game\s+)?[A-Za-z_]\w*\s*=\s*console\.to_game\.new", source):
                words.update(MEMBERS["game"])
        prefix = self._prefix()
        return sorted(w for w in words if w.lower().startswith(prefix.lower()) and w != prefix)

    def show_completion(self, _event=None):
        if self.completion:
            self.completion.destroy()
            self.completion = None
        suggestions = self._suggestions()
        if not suggestions:
            return "break"
        self.completion = tk.Toplevel(self.root)
        self.completion.overrideredirect(True)
        self.completion_list = tk.Listbox(self.completion, height=min(9, len(suggestions)),
                                          font=("Consolas", 10), background="#202631",
                                          foreground="#e5e7eb", selectbackground="#38577a")
        self.completion_list.pack()
        for value in suggestions:
            self.completion_list.insert("end", value)
        self.completion_list.selection_set(0)
        x = self.editor.winfo_rootx() + self.editor.winfo_width() // 3
        y = self.editor.winfo_rooty() + self.editor.winfo_height() // 2
        self.completion.geometry("+%d+%d" % (x, y))
        self.completion_list.bind("<Double-Button-1>", self._accept_completion)
        self.completion_list.bind("<Return>", self._accept_completion)
        self.completion_list.bind("<Escape>", lambda _e: self._close_completion())
        self.completion_list.focus_set()
        return "break"

    def _accept_completion(self, _event=None):
        if not self.completion_list:
            return "break"
        selection = self.completion_list.curselection()
        if not selection:
            return "break"
        value = self.completion_list.get(selection[0])
        prefix = self._prefix()
        if prefix:
            self.editor.delete("insert-%dc" % len(prefix), "insert")
        self.editor.insert("insert", value)
        self._close_completion()
        self.editor.focus_set()
        self._schedule_highlight()
        return "break"

    def _close_completion(self):
        if self.completion:
            self.completion.destroy()
        self.completion = None
        self.completion_list = None

    def _tab_key(self, _event):
        if self.completion and self.completion_list:
            return self._accept_completion()
        self.editor.insert("insert", "    ")
        return "break"

    def _enter_key(self, _event):
        line = self.editor.get("insert linestart", "insert")
        indent = re.match(r"\s*", line).group(0)
        if line.rstrip().endswith("{"):
            indent += "    "
        self.editor.insert("insert", "\n" + indent)
        self._schedule_highlight()
        return "break"

    def close(self):
        if self._confirm_discard():
            self.root.destroy()


def main():
    root = tk.Tk()
    SoftynScriptIDE(root)
    root.mainloop()


if __name__ == "__main__":
    main()
