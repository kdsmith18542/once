//! Links object files into executables with the system's linker, and runs them.

use anyhow::{bail, Context};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicU32, Ordering};

/// The library with `print` and `show`, which `build.rs` compiles.
const PROGRAM_RUNTIME: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/program-runtime.a"));

// The linker runs in a new directory and sees only these names. A file name that comes from a
// project could look like an option or a response file to it.
const OBJECT: &str = if cfg!(windows) { "program.obj" } else { "program.o" };
const RUNTIME: &str = if cfg!(windows) { "runtime.lib" } else { "runtime.a" };
const EXECUTABLE: &str = if cfg!(windows) { "program.exe" } else { "program" };

/// Link an object file and write the executable to `output`.
pub fn build_executable(object: &[u8], output: &Path) -> anyhow::Result<()> {
    let dir = link(object)?;
    // Write a new file. Changing the old one fails while it runs, and macOS doesn't start a changed program.
    match fs::remove_file(output) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => fs::copy(dir.0.join(EXECUTABLE), output),
    }
    .with_context(|| format!("Could not write {}", output.display()))?;
    Ok(())
}

/// Link an object file, run the program and return its exit code.
pub fn run(object: &[u8]) -> anyhow::Result<i32> {
    let dir = link(object)?;
    let mut program = Command::new(dir.0.join(EXECUTABLE))
        .spawn()
        .context("Could not start the program")?;
    // Unix can delete a running program, and then Ctrl-C leaves nothing behind
    let _dir = if cfg!(unix) { None } else { Some(dir) };
    Ok(exit_code(program.wait()?))
}

/// The exit code to pass on. Says why when the program didn't exit by itself.
#[cfg(unix)]
fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;

    match status.signal() {
        Some(signal) => {
            eprintln!("{}", stopped(&status.to_string()));
            // What a shell reports for a program stopped by a signal
            128 + signal
        }
        None => status.code().unwrap_or(1),
    }
}

/// The exit code to pass on. Says why when the program didn't exit by itself.
#[cfg(not(unix))]
fn exit_code(status: ExitStatus) -> i32 {
    let code = status.code().unwrap_or(1);
    // Windows exceptions, such as 0xC000001D for an illegal instruction
    if code as u32 >= 0xC000_0000 {
        eprintln!("{}", stopped(&status.to_string()));
    }
    code
}

fn stopped(status: &str) -> String {
    format!(
        "The program stopped: {status}. An array index out of bounds, an impossible division \
         or too much recursion can cause this."
    )
}

/// Link in a new directory, which then holds the executable.
fn link(object: &[u8]) -> anyhow::Result<TempDir> {
    let dir = TempDir::new().context("Could not create a temporary directory")?;
    fs::write(dir.0.join(OBJECT), object)?;
    fs::write(dir.0.join(RUNTIME), PROGRAM_RUNTIME)?;

    let mut linker = linker()?;
    let output = linker.current_dir(&dir.0).output().map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            anyhow::anyhow!("No linker found: `{}` isn't installed. {INSTALL_LINKER}", linker.get_program().to_string_lossy())
        } else {
            anyhow::Error::new(error).context("Could not start the linker")
        }
    })?;
    if !output.status.success() {
        bail!(
            "Linking failed ({}):\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(dir)
}

#[cfg(target_os = "macos")]
const INSTALL_LINKER: &str = "Install the Xcode command line tools: xcode-select --install";
#[cfg(all(windows, target_env = "msvc"))]
const INSTALL_LINKER: &str =
    "Install the Visual Studio Build Tools with the \"Desktop development with C++\" workload.";
#[cfg(all(windows, not(target_env = "msvc")))]
const INSTALL_LINKER: &str = "Install MinGW-w64, and add its bin directory to PATH.";
#[cfg(not(any(target_os = "macos", windows)))]
const INSTALL_LINKER: &str = "Install a C compiler, such as the gcc or clang package.";

/// The system's C compiler, which knows where the linker and the C library are.
#[cfg(not(all(windows, target_env = "msvc")))]
fn linker() -> anyhow::Result<Command> {
    let mut command = Command::new(if cfg!(windows) { "gcc" } else { "cc" });
    command.args([OBJECT, RUNTIME, "-o", EXECUTABLE]);
    if cfg!(target_os = "macos") {
        // On Apple silicon, an Intel `once` needs Intel programs
        command.args(["-arch", if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" }]);
        command.arg("-Wl,-dead_strip");
    } else {
        command.arg("-Wl,--gc-sections");
    }
    Ok(command)
}

/// The Visual Studio linker, with the C library and the Windows SDK. They aren't on PATH outside a
/// developer prompt.
#[cfg(all(windows, target_env = "msvc"))]
fn linker() -> anyhow::Result<Command> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let tools = msvc_tools(arch).with_context(|| format!("No linker found. {INSTALL_LINKER}"))?;
    let sdk = windows_sdk_libraries().with_context(|| format!("No Windows SDK found. {INSTALL_LINKER}"))?;

    let mut command = Command::new(tools.join("bin").join(format!("Host{arch}")).join(arch).join("link.exe"));
    command.args(["/NOLOGO", "/SUBSYSTEM:CONSOLE", OBJECT, RUNTIME]);
    command.arg(format!("/OUT:{EXECUTABLE}"));
    // The static C library, so that programs run on computers without Visual Studio
    command.args(["libcmt.lib", "libvcruntime.lib", "libucrt.lib", "kernel32.lib"]);
    for library in [tools.join("lib").join(arch), sdk.join("ucrt").join(arch), sdk.join("um").join(arch)] {
        let mut argument = std::ffi::OsString::from("/LIBPATH:");
        argument.push(library);
        command.arg(argument);
    }
    Ok(command)
}

/// The directory of the newest Visual Studio's C++ tools.
#[cfg(all(windows, target_env = "msvc"))]
fn msvc_tools(arch: &str) -> Option<PathBuf> {
    let component = if arch == "arm64" { "ARM64" } else { "x86.x64" };
    let vswhere = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    let output = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-property", "installationPath", "-utf8", "-requires"])
        .arg(format!("Microsoft.VisualStudio.Component.VC.Tools.{component}"))
        .output()
        .ok()?;
    let installation = String::from_utf8(output.stdout).ok()?;
    let vc = Path::new(installation.lines().next()?).join("VC");
    let version = vc.join("Auxiliary").join("Build").join("Microsoft.VCToolsVersion.default.txt");
    let version = fs::read_to_string(version).ok()?;
    Some(vc.join("Tools").join("MSVC").join(version.trim()))
}

/// The library directory of the newest Windows SDK.
#[cfg(all(windows, target_env = "msvc"))]
fn windows_sdk_libraries() -> Option<PathBuf> {
    let reg = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("reg.exe");
    let output = Command::new(reg)
        .args(["query", r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots", "/v", "KitsRoot10", "/reg:32"])
        .output()
        .ok()?;
    // KitsRoot10    REG_SZ    C:\Program Files (x86)\Windows Kits\10\
    let text = String::from_utf8_lossy(&output.stdout);
    let root = text.lines().find_map(|line| line.split_once("REG_SZ"))?.1.trim();
    fs::read_dir(Path::new(root).join("Lib"))
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join("um").is_dir() && path.join("ucrt").is_dir())
        .max_by_key(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            name.split('.').map(|part| part.parse().unwrap_or(0)).collect::<Vec<u32>>()
        })
}

/// A directory that only this user can open. It is deleted when the value goes out of scope.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        // TMPDIR may be relative, and the linker runs in another directory
        let parent = std::path::absolute(std::env::temp_dir())?;
        loop {
            let name = format!("once-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
            let path = parent.join(name);
            match builder.create(&path) {
                // A process that had this number before left it behind
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                result => return result.map(|()| TempDir(path)),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
