//! The download and what it started are stopped together, on every system: this one is run on
//! the Windows build as well, where they are told by who started whom and not as one group.
use std::{path::Path, process::{Command, Stdio}, time::{Duration, Instant}};
use elg_core::welcome::{Came, Download};

/// Waits for what comes soon, and gives up before the script's own programs would end by themselves.
fn wait_for(what: &str, data: &Path, mut came: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until { if came() { return } std::thread::sleep(Duration::from_millis(25)) }
    let left: Vec<String> = std::fs::read_dir(data).unwrap().flatten().filter(|f| f.path().is_file())
        .map(|f| format!("{}: {}", f.file_name().to_string_lossy(), String::from_utf8_lossy(&std::fs::read(f.path()).unwrap_or_default()))).collect();
    panic!("{what} never came\n{}", left.join("\n"))
}

/// Whether no program with this number runs any longer.
fn gone(pid: &str) -> bool {
    if cfg!(windows) { !Command::new("tasklist").args(["/NH", "/FI", &format!("PID eq {pid}")]).output().is_ok_and(|said| String::from_utf8_lossy(&said.stdout).contains(pid)) }
    else { !Command::new("kill").args(["-0", pid]).stderr(Stdio::null()).status().is_ok_and(|there| there.success()) }
}

fn part(data: &Path, bytes: usize) {
    std::fs::create_dir_all(data.join("models/meaning-1")).unwrap();
    std::fs::write(data.join("models/meaning-1/talk.onnx.part"), vec![0; bytes]).unwrap();
}

#[test]
fn a_download_that_is_held_back_stops_together_with_what_it_started_and_goes_on() {
    let t = tempfile::tempdir().unwrap();
    let (data, start) = (t.path(), Instant::now());
    // A script that starts a program of its own and waits for it, as the real one does with what
    // fetches.  Each run says who the two are and how much of the line it may take; both end when
    // the test is over.
    let mut d = if cfg!(windows) {
        std::fs::write(data.join("wait.ps1"), "for ($n = 0; $n -lt 300 -and -not (Test-Path (Join-Path $PSScriptRoot 'over')); $n++) { Start-Sleep -Milliseconds 200 }\n").unwrap();
        std::fs::write(data.join("fetch.ps1"), "$own = Start-Process powershell -PassThru -NoNewWindow -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('\"' + (Join-Path $PSScriptRoot 'wait.ps1') + '\"')\nAdd-Content (Join-Path $PSScriptRoot 'runs') \"$PID $($own.Id) $(if ($env:ELG_EASY) { $env:ELG_EASY } else { 'all' })\"\nWait-Process -Id $own.Id\n").unwrap();
        Download::with(|models| { let mut c = Command::new("powershell"); c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(models.parent()?.join("fetch.ps1")); Some(c) })
    } else {
        std::fs::write(data.join("fetch.sh"), "here=$(dirname \"$0\")\n(n=0; while [ ! -e \"$here/over\" ] && [ $n -lt 300 ]; do sleep 0.2; n=$((n+1)); done) &\necho \"$$ $! ${ELG_EASY:-all}\" >> \"$here/runs\"\nwait\n").unwrap();
        Download::with(|models| { let mut c = Command::new("sh"); c.arg(models.parent()?.join("fetch.sh")); Some(c) })
    };
    let runs = || std::fs::read_to_string(data.join("runs")).unwrap_or_default().lines().map(|run| run.split_whitespace().map(str::to_string).collect::<Vec<_>>()).filter(|run| run.len() == 3).collect::<Vec<_>>();
    d.start(data).unwrap();
    wait_for("the first run", data, || runs().len() == 1);
    let first = runs().remove(0);
    assert!(!gone(&first[0]) && !gone(&first[1]), "the script and what it started run");
    // Nine megabytes in ten seconds, and a meeting that listens: the download is stopped, and started
    // again with a third of the line.
    part(data, 3_000_000);
    assert_eq!(d.look(data, start, true), Came::Going);
    part(data, 12_000_000);
    assert_eq!(d.look(data, start + Duration::from_secs(10), true), Came::Going);
    wait_for("the end of the script and of what it started", data, || gone(&first[0]) && gone(&first[1]));
    wait_for("the second run", data, || runs().len() == 2);
    assert_eq!((first[2].as_str(), runs()[1][2].as_str()), ("all", "300000"));
    std::fs::write(data.join("over"), "").unwrap();
    wait_for("the end of the second run", data, || d.look(data, start + Duration::from_secs(10), true) == Came::Finished);
}
