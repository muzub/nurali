use laravel::console::{Console, command};

use crate::services::backup_manifest::{self, StagedManifestError};

fn fatal(console: &mut Console, tool: &str, error: impl std::fmt::Display) -> laravel::Result<()> {
    console.error(format!("{tool}: {error}"));
    std::process::exit(1);
}

/// Create a canonical signed backup manifest and its signature sidecar.
#[command("backup-manifest")]
async fn backup_manifest_command(
    /// Path to the manifest JSON input.
    #[arg(long = "input")]
    input: String,
    /// Path to write the canonical signed manifest.
    #[arg(long = "output")]
    output: String,
    /// Path to write the hex signature sidecar.
    #[arg(long = "signature-output")]
    signature_output: String,
    /// Validate as production and enforce the retention window.
    #[arg(long, default_value_t = false)]
    production: bool,
    /// Configuration name of the active signing key environment variable.
    #[arg(long = "key-env")]
    key_env: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let result: Result<String, StagedManifestError> = (|| {
        let manifest = backup_manifest::read_manifest_file(&input).map_err(|error| error.stage("read manifest"))?;
        if production {
            backup_manifest::validate_production_at(&manifest, now)
                .map_err(|error| error.stage("validate manifest"))?;
        } else {
            backup_manifest::validate_manifest(&manifest).map_err(|error| error.stage("validate manifest"))?;
        }
        let active_env = key_env.as_deref().unwrap_or(backup_manifest::DEFAULT_MANIFEST_KEY_ENV);
        let key =
            backup_manifest::load_signing_key_from_env(active_env).map_err(|error| error.stage("load signing key"))?;
        backup_manifest::write_signed_manifest(&manifest, &output, &signature_output, &key)
            .map_err(|error| error.stage("write manifest"))
    })();
    match result {
        Ok(line) => {
            console.line(line);
            Ok(())
        }
        Err(error) => fatal(console, "backup-manifest", error),
    }
}

/// Verify a backup manifest signature sidecar and retention window.
#[command("backup-verify")]
async fn backup_verify_command(
    /// Path to the canonical manifest JSON file.
    #[arg(long = "manifest")]
    manifest: String,
    /// Path to the hex signature sidecar file.
    #[arg(long = "signature")]
    signature: String,
    /// Validate as production (default) or non-production.
    #[arg(long = "production", default_value_t = true, action = clap::ArgAction::Set)]
    production: bool,
    /// Configuration name of the active signing key environment variable.
    #[arg(long = "key-env")]
    key_env: Option<String>,
    /// Configuration name of the previous signing keys environment variable.
    #[arg(long = "previous-key-env")]
    previous_key_env: Option<String>,
    /// Configuration name of the previous-key rotation deadline environment variable.
    #[arg(long = "previous-key-until-env")]
    previous_key_until_env: Option<String>,
    /// Optional distinct target deployment for a read-only restore plan summary.
    #[arg(long = "target-deployment")]
    target_deployment: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    match backup_manifest::verify_manifest_files_with_env(backup_manifest::VerifyManifestRequest {
        manifest_path: &manifest,
        signature_path: &signature,
        production,
        key_env: key_env.as_deref(),
        previous_key_env: previous_key_env.as_deref(),
        previous_until_env: previous_key_until_env.as_deref(),
        target_deployment: target_deployment.as_deref(),
        now,
    }) {
        Ok(line) => {
            console.line(line);
            Ok(())
        }
        Err(error) => fatal(console, "backup-verify", error),
    }
}
