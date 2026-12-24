using ICSharpCode.AvalonEdit.CodeCompletion;
using ICSharpCode.AvalonEdit.Document;
using ICSharpCode.AvalonEdit.Editing;
using ICSharpCode.AvalonEdit.Highlighting;
using ICSharpCode.AvalonEdit.Highlighting.Xshd;
using Microsoft.Win32;
using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Xml;

namespace SoftynScript.IDE;

public partial class MainWindow : Window
{
    private string? _currentFile;
    private string? _projectRoot;
    private bool _dirty;
    private bool _loadingDocument;
    private CompletionWindow? _completionWindow;
    private IHighlightingDefinition? _syntaxDefinition;

    private static readonly HashSet<string> IgnoredDirectories = new(StringComparer.OrdinalIgnoreCase)
    {
        ".git", "bin", "obj", "target", ".vs", ".idea"
    };

    private static readonly string[] Keywords =
    {
        "let", "fn", "pv", "pb", "if", "else", "while", "return",
        "break", "continue", "class", "enum", "use", "true", "false", "this"
    };

    private static readonly string[] Types =
    {
        "int8", "int16", "int32", "int64", "float32", "float64",
        "double", "string", "bool", "dict", "void"
    };

    private static readonly (string Name, string Description)[] Builtins =
    {
        ("print", "Write a value to the output."),
        ("len", "Get the length of a string, dictionary or array."),
        ("str", "Convert a value to a string."),
        ("int", "Convert a value to an integer."),
        ("float", "Convert a value to a floating-point number.")
    };

    private static readonly (string Name, string Description)[] ConsoleMembers =
    {
        ("print", "Write without a newline."),
        ("println", "Write a line to the output."),
        ("input", "Read a line from the console."),
        ("startswith", "Check whether a string starts with a prefix."),
        ("to_app", "Legacy desktop window API (not available in native 3.x)."),
        ("to_game", "Legacy game window API (not available in native 3.x).")
    };

    private static readonly (string Name, string Description)[] MathMembers =
    {
        ("sqrt", "Square root."),
        ("pow", "Raise a number to a power."),
        ("floor", "Round down."),
        ("ceil", "Round up."),
        ("abs", "Absolute value."),
        ("pi", "The mathematical constant π.")
    };

    private static readonly (string Name, string Description)[] LangkitMembers =
    {
        ("create", "Create a language specification."),
        ("keyword", "Add a language keyword."),
        ("type", "Add a language type."),
        ("operator", "Add an operator."),
        ("rule", "Add a token rule."),
        ("tokenize", "Tokenize source text."),
        ("build", "Build the language specification JSON."),
        ("save", "Save the language specification.")
    };

    public MainWindow()
    {
        InitializeComponent();
        LoadHighlighting();

        Editor.Document.TextChanged += (_, _) =>
        {
            if (_loadingDocument) return;
            _dirty = true;
            UpdateDocumentTitle();
        };
        Editor.TextArea.Caret.PositionChanged += (_, _) => UpdateCursorPosition();
        Editor.TextArea.TextEntered += Editor_TextEntered;
        PreviewKeyDown += MainWindow_PreviewKeyDown;

        Editor.Text = "fn main() {\n    console.println(\"Hello from SoftynScript 3!\");\n}\n\nmain();\n";
        _dirty = false;
        UpdateDocumentTitle();
        UpdateCursorPosition();
        Editor.Focus();
    }

    private void LoadHighlighting()
    {
        try
        {
            var path = Path.Combine(AppContext.BaseDirectory, "Syntax", "SoftynScript.xshd");
            if (!File.Exists(path))
                path = Path.Combine(AppContext.BaseDirectory, "SoftynScript.xshd");
            if (!File.Exists(path))
            {
                StatusText.Text = "Syntax theme file not found";
                return;
            }

            using var reader = XmlReader.Create(path);
            _syntaxDefinition = HighlightingLoader.Load(reader, HighlightingManager.Instance);
            HighlightingManager.Instance.RegisterHighlighting(
                "SoftynScript", new[] { ".ss" }, _syntaxDefinition);
            Editor.SyntaxHighlighting = _syntaxDefinition;
            StatusText.Text = "Syntax highlighting enabled";
        }
        catch (Exception exception)
        {
            StatusText.Text = "Syntax highlighting error: " + exception.Message;
        }
    }

    private void Editor_TextEntered(object? sender, TextCompositionEventArgs e)
    {
        if (e.Text == ".")
        {
            ShowCompletions(explicitRequest: true);
            return;
        }

        if (e.Text.Length == 1 && (char.IsLetterOrDigit(e.Text[0]) || e.Text[0] == '_'))
        {
            var before = GetTextBeforeCaretOnLine();
            var word = Regex.Match(before, @"[A-Za-z_]\w*$");
            if (word.Success && word.Length >= 2)
                ShowCompletions(explicitRequest: false);
        }
    }

    private string GetTextBeforeCaretOnLine()
    {
        var offset = Editor.TextArea.Caret.Offset;
        var before = Editor.Document.GetText(0, offset);
        var lineStart = before.LastIndexOf('\n');
        return before[(lineStart + 1)..];
    }

    private void ShowCompletions(bool explicitRequest)
    {
        if (_completionWindow is not null)
            return;

        var before = GetTextBeforeCaretOnLine();
        var items = BuildCompletionItems(before, explicitRequest);
        if (items.Count == 0)
            return;

        var window = new CompletionWindow(Editor.TextArea)
        {
            CloseAutomatically = true,
            ResizeMode = ResizeMode.NoResize,
            WindowStyle = WindowStyle.None,
            AllowsTransparency = true,
            Background = new SolidColorBrush(Color.FromRgb(20, 30, 44)),
            Foreground = new SolidColorBrush(Color.FromRgb(224, 235, 247))
        };
        window.CompletionList.ListBox.FontFamily = new FontFamily("Segoe UI");
        window.CompletionList.ListBox.FontSize = 12;
        foreach (var item in items)
            window.CompletionList.CompletionData.Add(item);

        _completionWindow = window;
        window.Closed += (_, _) =>
        {
            if (ReferenceEquals(_completionWindow, window))
                _completionWindow = null;
        };
        window.Show();
    }

    private List<CompletionData> BuildCompletionItems(string linePrefix, bool explicitRequest)
    {
        var source = Editor.Text;
        var items = new List<CompletionData>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        void Add(string name, string description, string? insertion = null)
        {
            if (seen.Add(name))
                items.Add(new CompletionData(name, description, insertion ?? name));
        }

        var member = Regex.Match(
            linePrefix,
            @"(?<receiver>[A-Za-z_]\w*)\.(?<prefix>[A-Za-z_]\w*)?$");

        if (member.Success)
        {
            var receiver = member.Groups["receiver"].Value;
            if (receiver == "console")
            {
                foreach (var entry in ConsoleMembers)
                    Add(entry.Name, entry.Description, entry.Name + (entry.Name is "pi" ? "" : "()"));
                return items;
            }
            if (receiver == "math")
            {
                foreach (var entry in MathMembers)
                    Add(entry.Name, entry.Description, entry.Name is "pi" ? "pi" : entry.Name + "()");
                return items;
            }
            if (receiver == "langkit")
            {
                foreach (var entry in LangkitMembers)
                    Add(entry.Name, entry.Description, entry.Name + "()");
                return items;
            }
            if (receiver == "this")
            {
                var className = FindEnclosingClassName(source, Editor.TextArea.Caret.Offset);
                if (className is not null)
                    AddClassMembers(source, className, Add);
                return items;
            }

            var variableType = FindVariableType(source, receiver);
            if (variableType == "string")
            {
                Add("startswith", "Check whether this string starts with a prefix.", "startswith()");
                return items;
            }
            if (variableType == "dict")
            {
                foreach (var name in new[] { "get", "set", "remove", "has", "keys", "values", "size" })
                    Add(name, "Dictionary method.", name is "keys" or "values" or "size" ? name + "()" : name + "()");
                return items;
            }
            if (variableType is not null && !Types.Contains(variableType))
            {
                AddClassMembers(source, variableType, Add);
                return items;
            }

            var enumMembers = FindEnumMembers(source, receiver);
            foreach (var value in enumMembers)
                Add(value, "Enum member.", value);
            return items;
        }

        var wordMatch = Regex.Match(linePrefix, @"(?<word>[A-Za-z_]\w*)$");
        var prefix = wordMatch.Success ? wordMatch.Groups["word"].Value : "";
        if (!explicitRequest && prefix.Length < 2)
            return items;

        foreach (var keyword in Keywords)
            Add(keyword, "SoftynScript keyword.");
        foreach (var type in Types)
            Add(type, "Built-in type.");
        foreach (var builtin in Builtins)
            Add(builtin.Name, builtin.Description, builtin.Name + "()");
        Add("console", "Console input and output namespace.");
        Add("math", "Mathematical functions and constants.");
        Add("langkit", "Language construction toolkit.");

        foreach (Match match in Regex.Matches(
            source,
            @"\blet\s+(?:(?<type>int8|int16|int32|int64|float32|float64|double|string|bool|dict)\s+)?(?<name>[A-Za-z_]\w*)(?:\s*:\s*(?<annotation>[A-Za-z_]\w*))?\s*="))
            Add(match.Groups["name"].Value, "Variable.");

        foreach (Match match in Regex.Matches(
            source,
            @"\blet\s+(?<type>[A-Z][A-Za-z0-9_]*)\s+(?<name>[A-Za-z_]\w*)\s*="))
            Add(match.Groups["name"].Value, "Object variable.");

        foreach (Match match in Regex.Matches(source, @"\bfn\s+(?<name>[A-Za-z_]\w*)\s*\("))
            Add(match.Groups["name"].Value, "User-defined function.", match.Groups["name"].Value + "()");

        foreach (Match match in Regex.Matches(source, @"\bclass\s+(?<name>[A-Za-z_]\w*)"))
            Add(match.Groups["name"].Value, "Class type.");

        foreach (Match match in Regex.Matches(source, @"\benum\s+(?<name>[A-Za-z_]\w*)"))
            Add(match.Groups["name"].Value, "Enum type.");

        return items;
    }

    private static string? FindVariableType(string source, string variableName)
    {
        var escaped = Regex.Escape(variableName);
        var match = Regex.Match(source,
            @"\blet\s+(?<type>[A-Za-z_]\w*)\s+" + escaped + @"\s*=");
        if (match.Success)
            return match.Groups["type"].Value;

        match = Regex.Match(source,
            @"\blet\s+" + escaped + @"\s*:\s*(?<type>[A-Za-z_]\w*)\s*=");
        return match.Success ? match.Groups["type"].Value : null;
    }

    private static string? FindEnclosingClassName(string source, int caretOffset)
    {
        var prefix = source[..Math.Min(caretOffset, source.Length)];
        var matches = Regex.Matches(prefix, @"\bclass\s+(?<name>[A-Za-z_]\w*)\s*\{");
        return matches.Count == 0 ? null : matches[^1].Groups["name"].Value;
    }

    private static List<string> FindEnumMembers(string source, string enumName)
    {
        var escaped = Regex.Escape(enumName);
        var match = Regex.Match(source,
            @"\benum\s+" + escaped + @"\s*\{(?<body>[^}]*)\}");
        if (!match.Success)
            return new List<string>();

        return Regex.Matches(match.Groups["body"].Value, @"\b([A-Za-z_]\w*)\b")
            .Select(m => m.Groups[1].Value)
            .Where(name => !new[] { "true", "false" }.Contains(name))
            .Distinct(StringComparer.Ordinal)
            .ToList();
    }

    private static void AddClassMembers(
        string source,
        string className,
        Action<string, string, string?> add)
    {
        var escaped = Regex.Escape(className);
        var match = Regex.Match(source,
            @"\bclass\s+" + escaped + @"\s*\{");
        if (!match.Success)
            return;

        var openBrace = source.IndexOf('{', match.Index);
        var depth = 1;
        var end = openBrace + 1;
        while (end < source.Length && depth > 0)
        {
            if (source[end] == '{') depth++;
            else if (source[end] == '}') depth--;
            end++;
        }
        if (depth != 0)
            return;

        var body = source[(openBrace + 1)..(end - 1)];
        foreach (Match field in Regex.Matches(
            body,
            @"\blet\s+(?:(?:int8|int16|int32|int64|float32|float64|double|string|bool|dict)\s+)?(?<name>[A-Za-z_]\w*)\s*(?:\:\s*[A-Za-z_]\w*)?\s*="))
            add(field.Groups["name"].Value, "Class field.", field.Groups["name"].Value);

        foreach (Match method in Regex.Matches(
            body,
            @"\bfn\s+(?<name>[A-Za-z_]\w*)\s*\("))
            add(method.Groups["name"].Value, "Class method.", method.Groups["name"].Value + "()");
    }

    private void MainWindow_PreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (Keyboard.Modifiers == ModifierKeys.Control && e.Key == Key.S)
        {
            SaveDocument();
            e.Handled = true;
        }
        else if (Keyboard.Modifiers == ModifierKeys.Control && e.Key == Key.Space)
        {
            ShowCompletions(explicitRequest: true);
            e.Handled = true;
        }
        else if (e.Key == Key.F5)
        {
            _ = ExecuteAsync("run");
            e.Handled = true;
        }
        else if (e.Key == Key.F6)
        {
            _ = ExecuteAsync("check");
            e.Handled = true;
        }
    }

    private void UpdateDocumentTitle()
    {
        var name = _currentFile is null ? "Untitled.ss" : Path.GetFileName(_currentFile);
        DocumentTitle.Text = name + (_dirty ? "  •" : "");
        Title = $"SoftynScript Studio - {name}{(_dirty ? " *" : "")}";
    }

    private void UpdateCursorPosition()
    {
        var position = Editor.TextArea.Caret.Position;
        CursorText.Text = $"Ln {position.Line}, Col {position.Column}";
    }

    private bool ConfirmDiscardChanges()
    {
        if (!_dirty) return true;
        var answer = MessageBox.Show(
            "There are unsaved changes. Save them before continuing?",
            "Unsaved changes", MessageBoxButton.YesNoCancel, MessageBoxImage.Warning);
        if (answer == MessageBoxResult.Cancel) return false;
        if (answer == MessageBoxResult.Yes) return SaveDocument();
        return true;
    }

    private bool SaveDocument()
    {
        if (_currentFile is null)
        {
            var dialog = new SaveFileDialog
            {
                Filter = "SoftynScript source (*.ss)|*.ss|All files (*.*)|*.*",
                DefaultExt = ".ss",
                AddExtension = true,
                FileName = "main.ss"
            };
            if (dialog.ShowDialog(this) != true) return false;
            _currentFile = dialog.FileName;
            _projectRoot ??= Path.GetDirectoryName(_currentFile);
        }

        try
        {
            File.WriteAllText(_currentFile, Editor.Text);
            _dirty = false;
            UpdateDocumentTitle();
            StatusText.Text = "Saved: " + _currentFile;
            RefreshProjectTree();
            return true;
        }
        catch (Exception exception)
        {
            MessageBox.Show(exception.Message, "Could not save file",
                MessageBoxButton.OK, MessageBoxImage.Error);
            return false;
        }
    }

    private void LoadFile(string path)
    {
        if (!ConfirmDiscardChanges()) return;
        try
        {
            _loadingDocument = true;
            Editor.Text = File.ReadAllText(path);
            _currentFile = Path.GetFullPath(path);
            _projectRoot ??= Path.GetDirectoryName(_currentFile);
            _dirty = false;
            UpdateDocumentTitle();
            StatusText.Text = "Opened: " + _currentFile;
            if (_syntaxDefinition is not null &&
                _currentFile.EndsWith(".ss", StringComparison.OrdinalIgnoreCase))
                Editor.SyntaxHighlighting = _syntaxDefinition;
            RefreshProjectTree();
        }
        catch (Exception exception)
        {
            MessageBox.Show(exception.Message, "Could not open file",
                MessageBoxButton.OK, MessageBoxImage.Error);
        }
        finally
        {
            _loadingDocument = false;
        }
    }

    private void OpenFile_Click(object sender, RoutedEventArgs e)
    {
        if (!ConfirmDiscardChanges()) return;
        var dialog = new OpenFileDialog
        {
            Filter = "SoftynScript source (*.ss)|*.ss|All files (*.*)|*.*",
            CheckFileExists = true
        };
        if (dialog.ShowDialog(this) == true) LoadFile(dialog.FileName);
    }

    private void Save_Click(object sender, RoutedEventArgs e) => SaveDocument();

    private void NewFile_Click(object sender, RoutedEventArgs e)
    {
        if (!ConfirmDiscardChanges()) return;
        var dialog = new SaveFileDialog
        {
            Filter = "SoftynScript source (*.ss)|*.ss",
            DefaultExt = ".ss",
            AddExtension = true,
            FileName = "main.ss"
        };
        if (dialog.ShowDialog(this) != true) return;
        _currentFile = dialog.FileName;
        _projectRoot ??= Path.GetDirectoryName(_currentFile);
        _loadingDocument = true;
        Editor.Text = "fn main() {\n    console.println(\"New SoftynScript program\");\n}\n\nmain();\n";
        _loadingDocument = false;
        _dirty = true;
        UpdateDocumentTitle();
        SaveDocument();
    }

    private void NewProject_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFolderDialog { Title = "Choose a folder for the new project" };
        if (dialog.ShowDialog(this) != true) return;
        var root = dialog.FolderName;
        var name = new DirectoryInfo(root).Name;
        var mainFile = Path.Combine(root, "main.ss");
        if (File.Exists(mainFile))
        {
            MessageBox.Show("That folder already contains main.ss.", "Project exists",
                MessageBoxButton.OK, MessageBoxImage.Information);
            return;
        }
        Directory.CreateDirectory(Path.Combine(root, "libs"));
        File.WriteAllText(mainFile,
            $"fn main() {{\n    console.println(\"Hello from {name}!\");\n}}\n\nmain();\n");
        _projectRoot = root;
        LoadFile(mainFile);
    }

    private void OpenProject_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFolderDialog { Title = "Open a SoftynScript project folder" };
        if (dialog.ShowDialog(this) != true) return;
        if (!ConfirmDiscardChanges()) return;
        _projectRoot = dialog.FolderName;
        var mainFile = Path.Combine(_projectRoot, "main.ss");
        if (File.Exists(mainFile)) LoadFile(mainFile);
        else
        {
            _currentFile = null;
            _loadingDocument = true;
            Editor.Text = "// Select a .ss file from the project tree.\n";
            _loadingDocument = false;
            _dirty = false;
            UpdateDocumentTitle();
            RefreshProjectTree();
        }
    }

    private void RefreshProject_Click(object sender, RoutedEventArgs e) => RefreshProjectTree();

    private void RefreshProjectTree()
    {
        ProjectTree.Items.Clear();
        if (_projectRoot is null || !Directory.Exists(_projectRoot)) return;
        var root = new TreeViewItem
        {
            Header = Path.GetFileName(_projectRoot.TrimEnd(Path.DirectorySeparatorChar)),
            Tag = _projectRoot,
            IsExpanded = true,
            Foreground = Brushes.LightSteelBlue
        };
        ProjectTree.Items.Add(root);
        AddDirectoryItems(root, _projectRoot, 0);
    }

    private static void AddDirectoryItems(TreeViewItem parent, string directory, int depth)
    {
        if (depth > 8) return;
        IEnumerable<string> folders;
        IEnumerable<string> files;
        try
        {
            folders = Directory.GetDirectories(directory)
                .Where(path => !IgnoredDirectories.Contains(Path.GetFileName(path)))
                .OrderBy(path => Path.GetFileName(path));
            files = Directory.GetFiles(directory).OrderBy(path => Path.GetFileName(path));
        }
        catch (UnauthorizedAccessException)
        {
            return;
        }

        foreach (var folder in folders)
        {
            var item = new TreeViewItem
            {
                Header = Path.GetFileName(folder),
                Tag = folder,
                Foreground = Brushes.LightSteelBlue
            };
            parent.Items.Add(item);
            AddDirectoryItems(item, folder, depth + 1);
        }
        foreach (var file in files)
        {
            var extension = Path.GetExtension(file);
            if (!extension.Equals(".ss", StringComparison.OrdinalIgnoreCase) &&
                !extension.Equals(".sbc", StringComparison.OrdinalIgnoreCase) &&
                !Path.GetFileName(file).Equals("README.md", StringComparison.OrdinalIgnoreCase))
                continue;
            parent.Items.Add(new TreeViewItem { Header = Path.GetFileName(file), Tag = file });
        }
    }

    private void ProjectTree_SelectedItemChanged(object sender, RoutedPropertyChangedEventArgs<object> e)
    {
        if (e.NewValue is TreeViewItem item && item.Tag is string path && File.Exists(path))
            StatusText.Text = path;
    }

    private void ProjectTree_MouseDoubleClick(object sender, MouseButtonEventArgs e)
    {
        if (ProjectTree.SelectedItem is TreeViewItem item && item.Tag is string path && File.Exists(path))
            LoadFile(path);
    }

    private async void Check_Click(object sender, RoutedEventArgs e) => await ExecuteAsync("check");
    private async void Run_Click(object sender, RoutedEventArgs e) => await ExecuteAsync("run");

    private string FindRuntime()
    {
        var besideIde = Path.Combine(AppContext.BaseDirectory, "ss.exe");
        if (File.Exists(besideIde)) return besideIde;

        var directory = new DirectoryInfo(AppContext.BaseDirectory);
        for (var depth = 0; directory is not null && depth < 8; depth++, directory = directory.Parent)
        {
            var candidate = Path.Combine(directory.FullName, "native", "target", "release", "ss.exe");
            if (File.Exists(candidate)) return candidate;
        }
        return "ss.exe";
    }

    private async Task ExecuteAsync(string command)
    {
        if (_currentFile is null || _dirty)
        {
            if (!SaveDocument()) return;
        }
        if (_currentFile is null || !File.Exists(_currentFile))
        {
            Output.Text = "Save the source file before running it.";
            return;
        }

        var start = new ProcessStartInfo(FindRuntime())
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true,
            WorkingDirectory = _projectRoot ?? Path.GetDirectoryName(_currentFile)!
        };
        start.ArgumentList.Add(command);
        start.ArgumentList.Add(_currentFile);

        try
        {
            Output.Text = $"$ ss {command} \"{_currentFile}\"\n";
            StatusText.Text = command == "run" ? "Running..." : "Checking...";
            using var process = new Process { StartInfo = start };
            if (!process.Start())
                throw new InvalidOperationException("The native runtime process could not be started.");

            var stdoutTask = process.StandardOutput.ReadToEndAsync();
            var stderrTask = process.StandardError.ReadToEndAsync();
            await process.WaitForExitAsync();
            var stdout = await stdoutTask;
            var stderr = await stderrTask;

            Output.Text += stdout + stderr;
            if (process.ExitCode == 0)
            {
                StatusText.Text = command == "run" ? "Run completed" : "Syntax OK";
                Output.Foreground = new SolidColorBrush(Color.FromRgb(168, 213, 162));
            }
            else
            {
                StatusText.Text = $"Failed (exit code {process.ExitCode})";
                Output.Foreground = new SolidColorBrush(Color.FromRgb(255, 145, 145));
            }
        }
        catch (Exception exception)
        {
            Output.Text += exception.Message +
                "\n\nBuild the native runtime with cargo build --release or place ss.exe beside the IDE.";
            StatusText.Text = "Runtime unavailable";
            Output.Foreground = new SolidColorBrush(Color.FromRgb(255, 145, 145));
        }
    }

    private void ClearOutput_Click(object sender, RoutedEventArgs e)
    {
        Output.Clear();
        Output.Foreground = new SolidColorBrush(Color.FromRgb(168, 213, 162));
    }

    protected override void OnClosing(System.ComponentModel.CancelEventArgs e)
    {
        if (!ConfirmDiscardChanges())
        {
            e.Cancel = true;
            return;
        }
        base.OnClosing(e);
    }
}

internal sealed class CompletionData : ICompletionData
{
    public CompletionData(string text, string description, string insertionText)
    {
        Text = text;
        DescriptionText = description;
        InsertionText = insertionText;
    }

    public System.Windows.Media.ImageSource Image => null!;
    public string Text { get; }
    public object Content => Text;
    public object Description => DescriptionText;
    public double Priority => 0;
    private string DescriptionText { get; }
    private string InsertionText { get; }

    public void Complete(TextArea textArea, ISegment completionSegment, EventArgs insertionRequestEventArgs)
    {
        textArea.Document.Replace(completionSegment, InsertionText);
    }
}
