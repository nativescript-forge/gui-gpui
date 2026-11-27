//! Process helpers — port of the `run_command` family from `src-tauri/src/commands/ns.rs`.
//!
//! Everything runs through `CREATE_NO_WINDOW` on Windows so background commands
//! never flash a console window.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use super::ns::ResolvedCli;
use super::types::CommandResult;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Optional info needed to force-stop an app on a device after killing the CLI.
#[derive(Clone, Debug, Default)]
pub struct ActiveProcessInfo {
    pub action: String,
    pub device_id: Option<String>,
    pub package_name: Option<String>,
}

/// A running child process that can be terminated from the UI.
#[derive(Clone)]
pub struct ProcessHandle {
    pub child: Arc<Mutex<Option<Child>>>,
    pub info: Arc<Mutex<ActiveProcessInfo>>,
}

impl ProcessHandle {
    /// Terminates the process (and, on Windows, its whole tree).
    pub fn terminate(&self) {
        let pid = {
            let mut guard = match self.child.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match guard.take() {
                Some(child) => child.id(),
                None => return,
            }
        };

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = pid;
        }

        // Force-stop the app on the device when we know which one it is.
        let info = self.info.lock().map(|i| i.clone()).unwrap_or_default();
        if let (Some(device_id), Some(pkg)) = (info.device_id.clone(), info.package_name.clone()) {
            if info.action.contains("android") {
                let adb = if cfg!(target_os = "windows") { "adb.exe" } else { "adb" };
                let mut cmd = Command::new(adb);
                cmd.args(["-s", &device_id, "shell", "am", "force-stop", &pkg]);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let _ = cmd.output();
            }
        }
    }
}

/// Runs a command and captures all of its output.
pub fn run_command(program: &str, args: &[&str], cwd: Option<&str>) -> Result<CommandResult, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let lower = program.to_ascii_lowercase();
        let needs_shell = lower.ends_with(".cmd") || lower.ends_with(".bat");

        if !needs_shell {
            let mut cmd = Command::new(program);
            cmd.args(args);
            if let Some(cwd) = cwd {
                cmd.current_dir(cwd);
            }
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Ok(output) = cmd.output() {
                return Ok(CommandResult {
                    status_code: output.status.code(),
                    stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                    stderr: String::from_utf8_lossy(&output.stderr).to_string(),
                    command: Some(format!("{} {}", program, args.join(" "))),
                    resolved_path: Some(program.to_string()),
                });
            }
        }

        // `.cmd`/`.bat` (and raw failures) must go through the shell.
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(program).args(args);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        let output = cmd.output().map_err(|e| e.to_string())?;
        Ok(CommandResult {
            status_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            command: Some(format!("cmd /C {} {}", program, args.join(" "))),
            resolved_path: Some(program.to_string()),
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = Command::new(program);
        cmd.args(args);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        let output = cmd.output().map_err(|e| e.to_string())?;
        Ok(CommandResult {
            status_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            command: Some(format!("{} {}", program, args.join(" "))),
            resolved_path: Some(program.to_string()),
        })
    }
}

pub fn run_command_vec(
    program: &str,
    args: Vec<String>,
    cwd: Option<&str>,
) -> Result<CommandResult, String> {
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_command(program, &refs, cwd)
}

/// Runs a resolved CLI together with the CLI's own base args.
pub fn run_resolved(cli: &ResolvedCli, args: &[&str], cwd: Option<&str>) -> Result<CommandResult, String> {
    super::ns::setup_environment();
    let mut full_args = cli.base_args.clone();
    full_args.extend(args.iter().map(|a| a.to_string()));
    run_command_vec(&cli.launcher, full_args, cwd)
}

/// Spawns a command streaming stdout/stderr into `on_log`, reporting status
/// transitions through `on_status`. Returns a handle that can kill it.
pub fn spawn_streaming<L, S>(
    cli: &ResolvedCli,
    args: &[String],
    cwd: Option<&str>,
    action: String,
    device_id: Option<String>,
    package_name: Option<String>,
    on_log: L,
    on_status: S,
) -> Result<(ProcessHandle, std::thread::JoinHandle<Option<i32>>), String>
where
    L: Fn(String) + Send + Sync + 'static,
    S: Fn(String, Option<i32>) + Send + Sync + 'static,
{
    super::ns::setup_environment();

    let mut full_args = cli.base_args.clone();
    full_args.extend(args.iter().cloned());

    let mut cmd = Command::new(&cli.launcher);
    cmd.args(&full_args);
    cmd.env("CI", "true");
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let on_log = Arc::new(on_log);
    let on_status = Arc::new(on_status);

    on_status("starting".to_string(), None);
    let display = format!(
        "{} {}",
        cli.launcher,
        args.iter()
            .map(|a| a.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    on_log(format!("Executing: {}\n", super::util::redact_command(&display)));

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| {
        let message = format!("Failed to spawn command: {}\n", e);
        on_status("error".to_string(), None);
        on_log(message.clone());
        e.to_string()
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let shared_child = Arc::new(Mutex::new(Some(child)));
    let handle = ProcessHandle {
        child: shared_child.clone(),
        info: Arc::new(Mutex::new(ActiveProcessInfo {
            action: action.clone(),
            device_id: device_id.clone(),
            package_name,
        })),
    };

    // stdout reader
    if let Some(stdout) = stdout {
        let on_log = on_log.clone();
        let on_status = on_status.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                on_log(format!("{}\n", line));
                if line.contains("Preparing project...") || line.contains("Building project...") {
                    on_status("building".to_string(), None);
                } else if line.contains("Successfully synced on device")
                    || line.contains("Successfully installed on device")
                {
                    on_status("running".to_string(), None);
                }
            }
        });
    }

    // stderr reader
    if let Some(stderr) = stderr {
        let on_log = on_log.clone();
        let on_status = on_status.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                on_log(format!("{}\n", line));
                if line.to_lowercase().contains("error") {
                    on_status("error".to_string(), None);
                }
            }
        });
    }

    // Waiter thread: reports the final status and exit code.
    let waiter = {
        let on_status = on_status.clone();
        let on_log = on_log.clone();
        std::thread::spawn(move || {
            let status = loop {
                {
                    let mut guard = match shared_child.lock() {
                        Ok(g) => g,
                        Err(_) => break None,
                    };
                    match guard.as_mut() {
                        Some(process) => match process.try_wait() {
                            Ok(Some(status)) => break Some(status.code()),
                            Ok(None) => {}
                            Err(_) => break None,
                        },
                        None => break None,
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };

            match status {
                Some(code) => {
                    let ok = code == Some(0);
                    on_status(if ok { "finished".to_string() } else { "error".to_string() }, code);
                    on_log(format!(
                        "\n--- Process exited with code {} ---\n",
                        code.map(|c| c.to_string()).unwrap_or_else(|| "?".to_string())
                    ));
                }
                None => {
                    on_status("terminated".to_string(), None);
                    on_log("\n--- Process terminated ---\n".to_string());
                }
            }
            status.and_then(|c| c)
        })
    };

    Ok((handle, waiter))
}
