//! Windows Installer and Authenticode checks for a community entry: the product identity always,
//! the signature when the catalog names its certificate subject.
use std::path::Path;

use lantern_core::catalog::LanternApp;
use lantern_core::hosted_catalog::CommunityInstall;
use serde::Deserialize;

const READ_PACKAGE: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$path = $env:LANTERN_CHECK_MSI
$signature = Get-AuthenticodeSignature -LiteralPath $path
$signed = $signature.Status -eq 'Valid' -and $null -ne $signature.SignerCertificate
$subject = if ($signed) { $signature.SignerCertificate.Subject } else { '' }
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = $installer.OpenDatabase($path, 0)
$summary = $db.GetType().InvokeMember('SummaryInformation', 'GetProperty', $null, $db, @(0))
$template = $summary.GetType().InvokeMember('Property', 'GetProperty', $null, $summary, @(7))
$view = $db.OpenView('SELECT `Property`, `Value` FROM `Property`')
$view.Execute()
$values = @{}
while ($null -ne ($record = $view.Fetch())) {
    $type = $record.GetType()
    $name = $type.InvokeMember('StringData', 'GetProperty', $null, $record, @(1))
    if ($name -in 'ProductName', 'Manufacturer', 'UpgradeCode', 'ProductVersion') {
        $values[$name] = $type.InvokeMember('StringData', 'GetProperty', $null, $record, @(2))
    }
}
@{ name = $values.ProductName; publisher = $values.Manufacturer; upgrade = $values.UpgradeCode;
   version = $values.ProductVersion; signed = $signed; subject = $subject;
   template = $template } | ConvertTo-Json -Compress
"#;

const RELATED_PRODUCTS: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$installer = New-Object -ComObject WindowsInstaller.Installer
$list = $installer.GetType().InvokeMember('RelatedProducts', 'GetProperty', $null, $installer, @($env:LANTERN_MSI_UPGRADE))
foreach ($code in $list) { [Console]::WriteLine($code) }
"#;

fn powershell(script: &str, variable: &str, value: &std::ffi::OsStr) -> Result<String, String> {
    let root = std::env::var_os("SystemRoot").ok_or("Windows SystemRoot is missing")?;
    let program = Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output = crate::process::command(program)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script])
        .env(variable, value)
        .output()
        .map_err(|e| format!("could not start Windows Installer verification: {e}"))?;
    if !output.status.success() {
        return Err(format!("Windows Installer verification failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

#[derive(Clone, Deserialize)]
struct Observed {
    name: String,
    publisher: String,
    upgrade: String,
    version: String,
    /// Whether Windows validated an Authenticode signature; `subject` is empty when it did not.
    signed: bool,
    subject: String,
    template: String,
}

fn compare(observed: &Observed, app: &LanternApp, identity: &CommunityInstall, version: &str) -> Result<(), String> {
    // An entry that names a certificate must carry that signature; one that names none (the
    // catalog owner's own unsigned apps) is held to its product identity, release and checksum.
    if let Some(subject) = &identity.authenticode_subject {
        if !observed.signed {
            return Err("Windows did not validate the Authenticode signature".into());
        }
        if observed.subject != *subject {
            return Err("Windows validated the MSI signature, but its certificate subject differs from the catalog.".into());
        }
    }
    if !observed.template.split_once(';').is_some_and(|(arch, _)| arch.eq_ignore_ascii_case("x64")) {
        return Err("The signed package is not a Windows x64 MSI.".into());
    }
    if Some(observed.publisher.as_str()) != app.msi_publisher
        || observed.name != app.name
        || !observed.upgrade.trim_matches(['{', '}']).eq_ignore_ascii_case(&identity.upgrade_code)
        || observed.version != version
    {
        return Err("The MSI product identity or version differs from the signed catalog and release.".into());
    }
    Ok(())
}

pub(super) fn check(
    path: &Path,
    sha256: &str,
    app: &LanternApp,
    identity: &CommunityInstall,
    version: &str,
) -> Result<super::msi_batch::Held, String> {
    let path = super::msi_path(path)?;
    let held = super::msi_batch::hold(&path, sha256)?;
    let observed = powershell(READ_PACKAGE, "LANTERN_CHECK_MSI", path.as_os_str())?;
    compare(&serde_json::from_str(&observed).map_err(|e| format!("invalid Windows Installer metadata: {e}"))?, app, identity, version)?;
    Ok(held)
}

pub(crate) fn related_products(identity: &CommunityInstall) -> Result<Vec<String>, String> {
    let upgrade = format!("{{{}}}", identity.upgrade_code);
    let products = match powershell(RELATED_PRODUCTS, "LANTERN_MSI_UPGRADE", upgrade.as_ref()) {
        Ok(products) => products,
        // PowerShell can be missing, slow or locked down (Constrained Language Mode refuses COM objects);
        // an installed app must not look uninstalled because of that.
        Err(e) => {
            log::warn!("asking Windows Installer through PowerShell failed ({e}); reading its registration instead");
            return crate::msi_context::related_products_in_registry(&upgrade);
        }
    };
    Ok(products.lines().map(str::trim).filter(|code| crate::msi_context::valid_product_code(code)).map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_signature_with_unexpected_subject_is_rejected() {
        let app = &LanternApp { msi_publisher: Some("Example Org"), ..*LanternApp::by_id("pdfshelf").unwrap() };
        let identity = CommunityInstall {
            authenticode_subject: Some("CN=Expected".into()),
            upgrade_code: "E8E7E334-D5EE-40F7-98D3-0438B81E53C7".into(),
            msi_asset: "example-{version}-windows-x64.msi".into(),
            checksums: "SHA256SUMS.txt".into(),
        };
        let mut observed = Observed {
            name: app.name.into(),
            publisher: app.msi_publisher.unwrap().into(),
            upgrade: format!("{{{}}}", identity.upgrade_code),
            version: "0.1.0".into(),
            signed: true,
            subject: "CN=Other".into(),
            template: "x64;1033".into(),
        };
        assert!(compare(&observed, app, &identity, "0.1.0").unwrap_err().contains("certificate subject"));
        observed.subject = "CN=Expected".into();
        assert!(compare(&observed, app, &identity, "0.1.0").is_ok());
        let unsigned = Observed { signed: false, subject: String::new(), ..observed.clone() };
        assert!(compare(&unsigned, app, &identity, "0.1.0").unwrap_err().contains("Authenticode"), "a named certificate is required");
        let own = CommunityInstall { authenticode_subject: None, ..identity.clone() };
        assert!(compare(&unsigned, app, &own, "0.1.0").is_ok(), "an entry naming no certificate takes an unsigned MSI");
        assert!(compare(&unsigned, app, &own, "0.1.1").is_err(), "but still only its catalog version");
        assert!(compare(&observed, app, &identity, "0.1.1").is_err());
        observed.template = "Intel;1033".into();
        assert!(compare(&observed, app, &identity, "0.1.0").unwrap_err().contains("Windows x64 MSI"));
    }

    #[test]
    fn package_changed_after_download_is_refused_before_signature_processing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.msi");
        std::fs::write(&path, b"unexpected content").unwrap();
        let error = super::super::msi_batch::hold(&path, &"0".repeat(64)).err().unwrap();
        assert!(error.contains("changed after it was checked"));
    }
}
