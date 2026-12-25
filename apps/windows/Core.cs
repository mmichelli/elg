// The Windows app draws what the shared Rust core tells it.  The core runs
// as a helper process next to the app and is spoken to over its standard
// input and output, one JSON object per line.  No network is involved.
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;

namespace Elg;

public sealed class Core
{
    private readonly Process? process;
    private readonly DispatcherQueue ui;
    private readonly Dictionary<int, Action<JsonNode>> waiting = new();
    private int nextId = 1;

    public JsonNode State { get; private set; } = new JsonObject { ["phase"] = "none" };
    /// How many times the list of meetings has come: another number, another list.
    public int LibraryRead { get; private set; }
    /// The same for all the parts that grow with the years and with the meeting.
    public int LargeRead { get; private set; }
    public static readonly string[] Large = { "library", "everyone", "todo", "segments", "summary", "words" };
    public event Action? Changed;
    /// The welcome page as it is now; null when it is not shown, or has been left.
    public JsonNode? Welcome { get; private set; }
    public event Action? WelcomeMoved;
    public event Action<string>? Failed;
    /// Something Elg tells the user once, and which remark it is: the app treats a few of them in a way of their own.
    public event Action<string, string>? Said;
    /// A meeting's notes are done: where its note is, and what a notification says of them, which is nothing when they could not be written.
    public event Action<string, JsonNode?>? Written;
    /// An offer, to show lightly in the corner of the meeting and let go of.
    public event Action<string>? Tip;
    /// The update is downloaded and checked; its installer closes this app and starts the new one.
    public event Action? UpdateInstalling;

    public string Phase => State["phase"]?.GetValue<string>() ?? "none";
    public string Text(string key) => State[key]?.GetValue<string>() ?? "";

    public Core(DispatcherQueue ui)
    {
        this.ui = ui;
        var exe = Environment.GetEnvironmentVariable("ELG_SERVICE") ?? Path.Combine(AppContext.BaseDirectory, "elg-service.exe");
        try
        {
            process = Process.Start(new ProcessStartInfo(exe)
            {
                RedirectStandardInput = true, RedirectStandardOutput = true, UseShellExecute = false, CreateNoWindow = true,
                StandardOutputEncoding = Encoding.UTF8, StandardInputEncoding = new UTF8Encoding(false),
            });
        }
        catch (Exception) { process = null; }
        if (process is null) return;
        var reader = process.StandardOutput;
        Task.Run(async () =>
        {
            while (await reader.ReadLineAsync() is { } line)
            {
                JsonNode? reply;
                try { reply = JsonNode.Parse(line); } catch (JsonException) { continue; }
                if (reply is null) continue;
                ui.TryEnqueue(() => { try { Receive(reply); } catch (Exception e) { App.Note(e); } });
            }
            ui.TryEnqueue(Gone);
        });
    }

    public bool Running => process is not null;

    private void Receive(JsonNode reply)
    {
        if (reply["state"]?.DeepClone() is JsonObject now)
        {
            // The large parts come only when they are others than before.
            if (now.ContainsKey("library")) LibraryRead++;
            if (Large.Any(now.ContainsKey)) LargeRead++;
            foreach (var part in Large.Where(part => !now.ContainsKey(part)))
            {
                if (State.AsObject().Remove(part, out var asItWas)) now[part] = asItWas;
            }
            State = now;
        }
        if (reply["ok"]?.GetValue<bool>() == false) Failed?.Invoke(reply["error"]?.GetValue<string>() ?? "That didn't work. Try again.");
        if (reply["event"]?.GetValue<string>() == "said" && reply["text"]?.GetValue<string>() is { } said) Said?.Invoke(reply["about"]?.GetValue<string>() ?? "", said);
        if (reply["event"]?.GetValue<string>() == "written" && reply["path"]?.GetValue<string>() is { } written) Written?.Invoke(written, reply["ready"]);
        if (reply["event"]?.GetValue<string>() == "tip" && reply["text"]?.GetValue<string>() is { } tip) Tip?.Invoke(tip);
        if (reply["event"]?.GetValue<string>() == "welcome") { Welcome = reply["welcome"]?.DeepClone(); WelcomeMoved?.Invoke(); }
        if (reply["event"]?.GetValue<string>() == "update_installing") UpdateInstalling?.Invoke();
        if (reply["id"] is { } idNode && waiting.Remove(idNode.GetValue<int>(), out var done)) done(reply);
        // An answer without a state (to a key press) changes nothing on screen.
        if (reply["state"] is not null) Changed?.Invoke();
    }

    /// True once the core has stopped by itself.
    public bool Stopped { get; private set; }

    public int Send(string cmd, JsonObject? args = null, Action<JsonNode>? then = null)
    {
        var id = nextId;
        if (process is null || Stopped) return id;
        var body = args ?? new JsonObject();
        body["cmd"] = cmd;
        body["id"] = nextId;
        if (then is not null) waiting[nextId] = then;
        nextId++;
        try { process.StandardInput.WriteLine(body.ToJsonString()); process.StandardInput.Flush(); }
        catch (IOException) { Gone(); }
        return id;
    }

    private bool closing;
    private void Gone()
    {
        if (Stopped || closing) return;
        Stopped = true;
        Failed?.Invoke("Part of Elg has stopped, so it isn't listening any more. Restart Elg to carry on with this meeting.");
    }

    public void Close()
    {
        closing = true;
        try { process?.StandardInput.Close(); process?.WaitForExit(1500); if (process is { HasExited: false }) process.Kill(); }
        catch (Exception) { }
    }
}
