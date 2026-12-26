//! Site-specific, fail-closed additions to clean recovery.
use crate::archive::Entry;
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, chown, symlink};
use std::path::Path;

pub const REQUEST: &str = "mihomo-meta@myfeed=1.19.35";
pub const BINARY: &str = "8483522a1a1b83e50869929547b518d427e5bdef9c7aad5f76f8e1256a2bb4c6";
const APK: &str = "6f98e17fb28d0ac7c0380cace2e7e006f749bba616aa8cd6cb729309271fee6b";

pub fn install(
    offline: bool,
    mut attempt: impl FnMut(u8) -> Result<(i32, String)>,
) -> Result<(i32, String)> {
    for n in 0..=2 {
        let (code, output) = attempt(n)?;
        let errors = output
            .lines()
            .filter(|line| line.starts_with("ERROR:"))
            .collect::<Vec<_>>();
        if !offline
            || code != 1
            || n == 2
            || errors != ["ERROR: mihomo-meta-1.19.35: UNTRUSTED signature"]
            || !output.contains("(1/1) Installing mihomo-meta (1.19.35)")
            || output.contains("Application dependencies cannot be resolved")
        {
            return Ok((code, output));
        }
    }
    unreachable!()
}

pub fn verify_cache(files: &BTreeMap<String, String>) -> Result<()> {
    let mut found = files
        .iter()
        .filter(|(p, _)| p.starts_with("mihomo-meta-") && p.ends_with(".apk"));
    if found.next().map(|(_, hash)| hash.as_str()) != Some(APK) || found.next().is_some() {
        bail!(
            "Smart core APK missing, conflicting or different from the pinned release. Check myfeed before rebuilding the cache."
        )
    }
    Ok(())
}

// Never apply this to a mounted installation. The firmware database copied
// into the inactive root may claim that the stock build is already installed.
pub fn unseed(upper: &Path) -> Result<()> {
    let db = upper.join("lib/apk/db/installed");
    let old = fs::read_to_string(&db)?;
    let mut out = String::new();
    for record in old.split_inclusive("\n\n") {
        if !record.lines().any(|l| l == "P:mihomo-meta") {
            out.push_str(record);
        }
    }
    if old != out {
        crate::util::atomic_write(&db, out.as_bytes(), 0o644)?;
    }
    Ok(())
}

const PINNED: &[(&str, &str)] = &[
    (
        "usr/libexec/zgo-yama",
        "583a9255e52249dcb47110975d66609a189760938a951fdcf7cd8057288b4475",
    ),
    (
        "etc/init.d/zgo-yama",
        "dc17b10ffac0631edb51fec8bd35145444110900af17d46bd918af5c96268ce8",
    ),
    (
        "etc/init.d/zgo-yama-health",
        "81be56e1167333c56a43a985fbcc746f1d3fa59c038abc727354dc25e3222be5",
    ),
    (
        "etc/init.d/zgo-yudp",
        "fef822b348330d80977f546b12fba46cfb83fa176be05ed52bb3837a6ee6a933",
    ),
    (
        "etc/init.d/zgo-yudp-health",
        "c3ef0007650a838346436e1799b9a0dcd5cf93a08610c7a9b150b017eea24727",
    ),
    (
        "etc/zgo-yama/health.sh",
        "fd88b464a51c486891430ff4357e60b4c82e704c1acb32a036695da31a683d1f",
    ),
    (
        "etc/zgo-yudp/health.sh",
        "11c81bebb1d8c081de4823606cde484d4cc8ffc3f90585094b33dd7e9ce08727",
    ),
    (
        "etc/capabilities/zgo-yama.json",
        "eaf853d5790df8440840f09a8a72b2a0371b08ed02d895f4baed6af28f39130a",
    ),
];

pub fn extra(path: &str) -> bool {
    if let Some(cert) = path.strip_prefix("etc/nikki/run/certs/") {
        return !cert.contains('/') && (cert.ends_with(".key") || cert.ends_with(".crt"));
    }
    matches!(path, "etc/nikki/run/Model.bin" | "etc/nikki/run/cache.db")
        || PINNED.iter().any(|(p, _)| *p == path)
}

pub fn validate(files: &[Entry]) -> Result<bool> {
    let find = |path: &str| {
        files
            .iter()
            .find(|e| e.path == path && e.kind == "file" && e.size > 0)
    };
    if !files
        .iter()
        .any(|e| e.path == "usr/libexec/zgo-yama" || e.path.starts_with("etc/init.d/zgo-y"))
    {
        return Ok(false);
    }
    for &(path, hash) in PINNED {
        if find(path).map(|e| e.sha256.as_str()) != Some(hash) {
            bail!("Missing or changed Tsubasa component: {path}");
        }
    }
    for path in [
        "etc/zgo-yama/client.toml",
        "etc/zgo-yudp/client.toml",
        "etc/zgo-yama/merge.sh",
        "etc/nikki/run/Model.bin",
        "etc/nikki/run/cache.db",
    ] {
        if find(path).is_none() {
            bail!("Incomplete Smart backup: {path}");
        }
    }
    Ok(true)
}

// Rebuild only these service links; never copy arbitrary /etc/rc.d entries.
pub fn finish(upper: &Path, files: &[Entry]) -> Result<()> {
    if !validate(files)? {
        return Ok(());
    }
    let passwd = fs::read_to_string(upper.join("etc/passwd"))?;
    for (name, user) in [("zgo-yama", "zgoyama"), ("zgo-yudp", "zgoyudp")] {
        let uid = passwd
            .lines()
            .find_map(|l| {
                let fields: Vec<_> = l.split(':').collect();
                if fields.len() == 7
                    && fields[0] == user
                    && fields[3] == "65534"
                    && fields[6] == "/bin/false"
                {
                    fields[2].parse::<u32>().ok()
                } else {
                    None
                }
            })
            .filter(|uid| *uid > 0)
            .with_context(|| format!("Missing restricted account {user}"))?;
        let dir = upper.join("etc").join(name);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o711))?;
        let conf = dir.join("client.toml");
        fs::set_permissions(&conf, fs::Permissions::from_mode(0o400))?;
        chown(&conf, Some(uid), Some(65534))?;
        for (suffix, start, stop) in [("", 98, 11), ("-health", 99, 10)] {
            let service = format!("{name}{suffix}");
            for prefix in [format!("S{start}"), format!("K{stop}")] {
                symlink(
                    format!("../init.d/{service}"),
                    upper.join(format!("etc/rc.d/{prefix}{service}")),
                )?;
            }
        }
    }
    for &(p, _) in PINNED {
        let mode = if p.ends_with(".json") {
            0o644
        } else if p.ends_with("health.sh") {
            0o700
        } else {
            0o755
        };
        fs::set_permissions(upper.join(p), fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

#[test]
fn offline_smart_retry_is_bounded_and_specific() {
    let msg =
        "(1/1) Installing mihomo-meta (1.19.35)\nERROR: mihomo-meta-1.19.35: UNTRUSTED signature";
    for (offline, output, tries) in [
        (true, msg.to_owned(), 3),
        (false, msg.to_owned(), 1),
        (true, format!("{msg}\nERROR: unrelated"), 1),
        (true, msg.replace("UNTRUSTED signature", "disk full"), 1),
        (
            true,
            format!("Application dependencies cannot be resolved: {msg}"),
            1,
        ),
    ] {
        let mut calls = 0;
        assert_eq!(
            install(offline, |_| {
                calls += 1;
                Ok((1, output.clone()))
            })
            .unwrap()
            .0,
            1
        );
        assert_eq!(calls, tries);
    }
    assert_eq!(
        install(true, |n| Ok((i32::from(n < 2), msg.to_owned())))
            .unwrap()
            .0,
        0
    );
    assert!(
        install(true, |n| {
            if n > 0 {
                bail!("changed cache")
            }
            Ok((1, msg.to_owned()))
        })
        .is_err()
    );
}
