using Microsoft.Win32;
using System.Diagnostics;
using System.IO;
using System.Windows;
namespace SoftynScript.IDE;
public partial class MainWindow : Window
{
    private string? _file;
    public MainWindow() { InitializeComponent(); }
    private void Open_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog { Filter = "SoftynScript (*.ss)|*.ss|All files (*.*)|*.*" };
        if (dialog.ShowDialog() == true) { _file = dialog.FileName; Editor.Text = File.ReadAllText(_file); StatusText.Text = _file; }
    }
    private void Save_Click(object sender, RoutedEventArgs e)
    {
        if (_file is null) { var dialog = new SaveFileDialog { Filter = "SoftynScript (*.ss)|*.ss", DefaultExt = ".ss" }; if (dialog.ShowDialog() != true) return; _file = dialog.FileName; }
        File.WriteAllText(_file, Editor.Text); StatusText.Text = "Saved: " + _file;
    }
    private async void Check_Click(object sender, RoutedEventArgs e) => await ExecuteAsync("check");
    private async void Run_Click(object sender, RoutedEventArgs e) => await ExecuteAsync("run");
    private async Task ExecuteAsync(string command)
    {
        try
        {
            var path = Path.Combine(Path.GetTempPath(), "softynscript-" + Guid.NewGuid().ToString("N") + ".ss");
            await File.WriteAllTextAsync(path, Editor.Text);
            var start = new ProcessStartInfo("ss.exe") { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true, CreateNoWindow = true };
            start.ArgumentList.Add(command); start.ArgumentList.Add(path);
            using var process = Process.Start(start) ?? throw new InvalidOperationException("Could not start ss.exe. Put it next to the IDE or in PATH.");
            var stdout = await process.StandardOutput.ReadToEndAsync(); var stderr = await process.StandardError.ReadToEndAsync();
            await process.WaitForExitAsync(); Output.Text = stdout + stderr; StatusText.Text = process.ExitCode == 0 ? "Completed" : "Error";
            File.Delete(path);
        }
        catch (Exception ex) { Output.Text = ex.Message; StatusText.Text = "Runtime unavailable"; }
    }
}
