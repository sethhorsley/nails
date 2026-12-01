//! `nails credentials:edit` and `nails credentials:show`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use nails::credentials as creds;

fn environment(args: &[String]) -> Option<String> {
    args.iter().position(|a| a == "--environment" || a == "-e").and_then(|i| args.get(i + 1).cloned())
}

fn template() -> String {
    let secret: String = (0..4).map(|_| creds::generate_key()).collect();
    format!(
        "# aws:\n#   access_key_id: 123\n#   secret_access_key: 345\n\n# Used as the base secret for all MessageVerifiers in Nails, including the one protecting cookies.\nsecret_key_base: {secret}\n"
    )
}

fn write_key(root: &Path, rel: &str) -> Result<(), String> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, creds::generate_key()).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    println!("      \x1b[1;32mcreate\x1b[0m  {rel}");
    Ok(())
}

/// Creates the key and an encrypted credentials file if they don't exist.
pub fn init(root: &Path, env: Option<&str>) -> Result<(), String> {
    let (file_rel, key_rel) = match env {
        Some(env) => (format!("config/credentials/{env}.yml.enc"), format!("config/credentials/{env}.key")),
        None => ("config/credentials.yml.enc".to_string(), "config/master.key".to_string()),
    };
    if root.join(&file_rel).exists() {
        return Ok(());
    }
    if !root.join(&key_rel).exists() && std::env::var("NAILS_MASTER_KEY").is_err() {
        write_key(root, &key_rel)?;
    }
    let key = creds::read_key(&root.join(&key_rel)).ok_or("missing key")?;
    std::fs::write(root.join(&file_rel), creds::encrypt(template().as_bytes(), &key).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())?;
    println!("      \x1b[1;32mcreate\x1b[0m  {file_rel}");
    for line in ["/config/master.key", "/config/credentials/*.key"] {
        let _ = crate::append_line(root, ".gitignore", line);
    }
    Ok(())
}

/// Opens the decrypted credentials in $VISUAL/$EDITOR and re-encrypts on save.
pub fn edit(root: &Path, args: &[String]) -> Result<(), String> {
    let env = environment(args);
    init(root, env.as_deref())?;
    let env_name = env.clone().unwrap_or_else(|| std::env::var("NAILS_ENV").unwrap_or_else(|_| "development".into()));
    let (file, _) = creds::paths(root, &env_name);
    let editor = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).map_err(|_| {
        "No $EDITOR to open file in. Assign one like this:\n\nEDITOR=\"code --wait\" nails credentials:edit\n\nFor editors that fork and exit immediately, it's important to pass a wait flag;\notherwise, the credentials will be saved immediately with no chance to edit.".to_string()
    })?;
    let plain = creds::read(root, &env_name).map_err(|e| e.to_string())?.unwrap_or_default();

    let tmp = std::env::temp_dir().join(format!("nails-credentials-{}.yml", std::process::id()));
    std::fs::write(&tmp, &plain).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    // `sh -c` lets EDITOR carry flags, e.g. "code --wait".
    let status = Command::new("sh").args(["-c", &format!("{editor} \"$1\""), "sh"]).arg(&tmp).status();
    let edited = std::fs::read_to_string(&tmp);
    let _ = std::fs::remove_file(&tmp);
    status.map_err(|e| format!("could not run {editor}: {e}"))?;
    let edited = edited.map_err(|e| e.to_string())?;

    if edited == plain {
        println!("File encrypted and saved. (No changes made.)");
        return Ok(());
    }
    creds::write(root, &env_name, &edited).map_err(|e| e.to_string())?;
    println!("File encrypted and saved: {}", file.strip_prefix(root).unwrap_or(&file).display());
    Ok(())
}

/// Prints the decrypted credentials.
pub fn show(root: &Path, args: &[String]) -> Result<(), String> {
    let env = environment(args).unwrap_or_else(|| std::env::var("NAILS_ENV").unwrap_or_else(|_| "development".into()));
    match creds::read(root, &env).map_err(|e| e.to_string())? {
        Some(yaml) => print!("{yaml}"),
        None => println!("No credentials found. Run `nails credentials:edit` to create them."),
    }
    Ok(())
}
