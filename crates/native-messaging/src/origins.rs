use serde::Deserialize;
use std::{ffi::OsString, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ids {
    host: String,
    chromium_id: String,
    firefox_id: String,
}

// The browser also checks its manifest. Arguments alone do not authenticate
// local processes. The vault still requires a fresh passphrase for each port.
pub fn allowed(args: &[OsString]) -> bool {
    let ids: Ids = serde_json::from_str(include_str!("../../../apps/extension/identifiers.json"))
        .expect("embedded browser identifiers");
    let origin = format!("chrome-extension://{}/", ids.chromium_id);
    match args {
        [arg] => arg == origin.as_str(),
        [arg, handle] if arg == origin.as_str() => handle
            .to_str()
            .and_then(|s| s.strip_prefix("--parent-window="))
            .is_some_and(|h| h.parse::<u64>().is_ok()),
        [manifest, id] => {
            id == ids.firefox_id.as_str()
                && Path::new(manifest).is_absolute()
                && Path::new(manifest)
                    .file_name()
                    .is_some_and(|name| name == format!("{}.json", ids.host).as_str())
        }
        _ => false,
    }
}
