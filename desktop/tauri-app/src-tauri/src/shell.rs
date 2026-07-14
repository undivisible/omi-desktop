use std::process::Command;

pub fn run(program: String, args: Vec<String>) -> Result<String, String> {
    let args_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    Command::new(&program)
        .args(&args_refs)
        .output()
        .map_err(|e| format!("Failed to execute {}: {}", program, e))
        .and_then(|output| {
            if output.status.success() {
                String::from_utf8(output.stdout).map_err(|e| format!("Invalid UTF-8 output: {}", e))
            } else {
                let stderr = String::from_utf8(output.stderr).unwrap_or_default();
                Err(format!(
                    "{} exited with status {}: {}",
                    program,
                    output.status,
                    stderr.trim()
                ))
            }
        })
}
