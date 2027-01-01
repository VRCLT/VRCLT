//! VB-CABLE's installer, and VRChat's settings in the registry.
use super::Game;
use crate::platform;
use anyhow::{Result, ensure};
use std::io::ErrorKind;
use winreg::{
    RegKey, RegValue,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_DWORD},
};

const VRCHAT: &str = r"Software\VRChat\VRChat";
fn name(key: &RegKey, field: &str) -> String {
    let prefix = format!("{field}_h");
    key.enum_values()
        .flatten()
        .map(|(n, _)| n)
        .find(|n| n.starts_with(&prefix))
        .unwrap_or_else(|| {
            let hash = field
                .bytes()
                .fold(5381u32, |a, b| a.wrapping_mul(33) ^ u32::from(b));
            format!("{prefix}{hash}")
        })
}

// This action opens VB-Audio's own signed installer after the user chooses it.
pub async fn install_cable() -> Result<()> {
    use std::{
        env, fs,
        io::{Cursor, Read},
        os::windows::process::CommandExt,
        path::PathBuf,
        process::Command,
        time::Duration,
    };
    let mut response = reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()?
        .get("https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip")
        .send()
        .await?
        .error_for_status()?;
    let mut pack = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            pack.len() + chunk.len() <= 20 * 1024 * 1024,
            "VB-CABLE download too large"
        );
        pack.extend(chunk);
    }
    tokio::task::spawn_blocking(move||->Result<()>{
        let dir=tempfile::tempdir()?;let mut archive=zip::ZipArchive::new(Cursor::new(pack))?;let mut left=80u64*1024*1024;
        for i in 0..archive.len(){let member=archive.by_index(i)?;let relative=member.enclosed_name().ok_or_else(||anyhow::anyhow!("Invalid driver archive path"))?;let path=dir.path().join(relative);
            if member.is_dir(){fs::create_dir_all(&path)?;continue;}
            ensure!(member.size()<=left,"Driver archive too large");if let Some(parent)=path.parent(){fs::create_dir_all(parent)?;}
            let mut f=fs::File::create(&path)?;let n=std::io::copy(&mut member.take(left+1),&mut f)?;ensure!(n<=left,"Driver archive too large");left-=n;
        }
        let exe=dir.path().join("VBCABLE_Setup_x64.exe");ensure!(exe.is_file(),"VB-CABLE installer missing");
        let ps=PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(||r"C:\Windows".into())).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let status=Command::new(ps).creation_flags(0x08000000).env("VRCLT_CABLE_SETUP",&exe)
            .args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'
$s = Get-AuthenticodeSignature -LiteralPath $env:VRCLT_CABLE_SETUP
if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'BUREL VINCENT') { exit 91 }
$p = Start-Process -FilePath $env:VRCLT_CABLE_SETUP -WorkingDirectory (Split-Path -LiteralPath $env:VRCLT_CABLE_SETUP) -Verb RunAs -PassThru -Wait
exit $p.ExitCode"#]).status()?;
        ensure!(status.code()!=Some(91),"VB-Audio signature verification failed");
        ensure!(status.success()||status.code()==Some(3010),"Installer closed with status {status}");Ok(())
    }).await?
}
pub struct Changes(Vec<(String, Option<RegValue>, RegValue)>);
impl Changes {
    pub fn apply(mic: Option<&str>, osc: bool) -> Result<Self> {
        ensure!(
            platform::process_id("VRChat.exe").is_none(),
            "Close VRChat first"
        );
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(VRCHAT, KEY_READ | KEY_SET_VALUE)?;
        let mut plan = vec![];
        if let Some(mic) = mic {
            let text = mic.replacen('(', " (", 1).replace("  (", " (");
            for field in [
                "VRC_INPUT_MIC_DEVICE_NAME_VR",
                "VRC_INPUT_MIC_DEVICE_NAME_Desktop",
            ] {
                plan.push((
                    field,
                    RegValue {
                        bytes: format!("{text}\0").into_bytes(),
                        vtype: REG_BINARY,
                    },
                ));
            }
        }
        if osc {
            plan.push((
                "VRC_INPUT_OSC",
                RegValue {
                    bytes: 1u32.to_le_bytes().to_vec(),
                    vtype: REG_DWORD,
                },
            ));
        }
        let mut pending = vec![];
        for (field, value) in plan {
            let id = name(&key, field);
            let old = match key.get_raw_value(&id) {
                Ok(v) => Some(v),
                Err(e) if e.kind() == ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
            };
            pending.push((id, old, value));
        }
        let mut changed = Self(vec![]);
        for item in pending {
            if let Err(e) = key.set_raw_value(&item.0, &item.2) {
                changed.restore_key(&key)?;
                return Err(e.into());
            }
            changed.0.push(item);
        }
        Ok(changed)
    }
    fn restore_key(&self, key: &RegKey) -> Result<()> {
        for (id, previous, ours) in self.0.iter().rev() {
            if key
                .get_raw_value(id)
                .is_ok_and(|v| v.bytes == ours.bytes && v.vtype == ours.vtype)
            {
                if let Some(value) = previous {
                    key.set_raw_value(id, value)?;
                } else {
                    key.delete_value(id)?;
                }
            }
        }
        Ok(())
    }
    pub fn undo(&self) -> Result<()> {
        ensure!(
            platform::process_id("VRChat.exe").is_none(),
            "Close VRChat first"
        );
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(VRCHAT, KEY_READ | KEY_SET_VALUE)?;
        self.restore_key(&key)
    }
}
pub(super) fn game() -> Game {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(VRCHAT).ok();
    let game_mic = |field| {
        let key = key.as_ref()?;
        let id = name(key, field);
        if let Ok(value) = key.get_value::<String, _>(&id) {
            return Some(value.trim_end_matches('\0').to_owned());
        }
        Some(
            String::from_utf8_lossy(&key.get_raw_value(&id).ok()?.bytes)
                .trim_end_matches('\0')
                .to_owned(),
        )
    };
    Game {
        installed: key.is_some(),
        mics: [
            game_mic("VRC_INPUT_MIC_DEVICE_NAME_VR"),
            game_mic("VRC_INPUT_MIC_DEVICE_NAME_Desktop"),
        ],
        osc: key
            .as_ref()
            .and_then(|k| k.get_value::<u32, _>(name(k, "VRC_INPUT_OSC")).ok())
            .map(|v| v != 0),
        driver: RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\VBAudioVACMME")
            .is_ok(),
    }
}
