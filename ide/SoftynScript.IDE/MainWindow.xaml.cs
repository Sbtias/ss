using ICSharpCode.AvalonEdit.Highlighting;
using ICSharpCode.AvalonEdit.Highlighting.Xshd;
using Microsoft.Win32;
using System.Diagnostics;
using System.IO;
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

    private static readonly HashSet<string> IgnoredDirectories = new(StringComparer.OrdinalIgnoreCase)
    {
        ".git", "bin", "obj", "target", ".vs", ".idea"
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
        PreviewKeyDown += MainWindow_PreviewKeyDown;
        Editor.Text = "fn main() {\n    console.println(\"Hello from SoftynScript 3!\");\n}\n\nmain();\n";
        _dirty = false;
        UpdateDocumentTitle();
        UpdateCursorPosition();
    }

    private void LoadHighlighting()
    {
        try
        {
            var path = Path.Combine(AppContext.BaseDirectory, "Syntax", "SoftynScript.xshd");
            if (!File.Exists(path)) return;
            using var reader = XmlReader.Create(path);
            var definition = HighlightingLoader.Load(reader, HighlightingManager.Instance);
            HighlightingManager.Instance.RegisterHighlighting("SoftynScript", new[] { ".ss" }, definition);
            Editor.SyntaxHighlighting = definition;
        }
        catch (Exception exception)
        {
            StatusText.Text = "Syntax highlighting unavailable: " + exception.Message;
        }
    }

    private void MainWindow_PreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (Keyboard.Modifiers == ModifierKeys.Control && e.Key == Key.S)
        {
            SaveDocument();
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
        Title = $"SoftynScript Studio 3 - {name}{(_dirty ? " *" : "")}";
    }

    private void UpdateCursorPosition()
    {
        var position = Editor.TextArea.Caret.Position;
        CursorText.Text = $"Ln {position.Line}, Col {position.Column}";
    }

    private bool ConfirmDiscardChanges()
    {
        if (!_dirty) return true;
        var answer = MessageBox.Show("There are unsaved changes. Save them before continuing?",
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
            MessageBox.Show(exception.Message, "Could not save file", MessageBoxButton.OK, MessageBoxImage.Error);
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
            if (_currentFile.EndsWith(".ss", StringComparison.OrdinalIgnoreCase))
                Editor.SyntaxHighlighting = HighlightingManager.Instance.GetDefinition("SoftynScript");
            RefreshProjectTree();
        }
        catch (Exception exception)
        {
            MessageBox.Show(exception.Message, "Could not open file", MessageBoxButton.OK, MessageBoxImage.Error);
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
            if (!process.Start()) throw new InvalidOperationException("The native runtime process could not be started.");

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
            Output.Text += exception.Message + "\n\nBuild the native runtime with cargo build --release or place ss.exe beside the IDE.";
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
