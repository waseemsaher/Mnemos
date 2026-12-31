#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod access;
#[cfg(feature = "local-ai")]
mod local_ai;
mod preferences;
#[cfg(test)]
mod renderer_test;
mod session;

use access::{Prompt, Request, Transfer};
use preferences::Preferences;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use session::{Choice, Hub, PendingInfo, Reply, SessionInfo};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, async_runtime};
use tauri_plugin_dialog::DialogExt;
use zeroize::Zeroizing;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Selection {
    OpenDefault,
    NewDefault,
    Open,
    New,
    Restore,
    Incognito,
}

#[derive(Serialize)]
struct StartInfo {
    default_exists: bool,
    preferences: Preferences,
}

async fn worker<T: Send + 'static>(f: impl FnOnce() -> Reply<T> + Send + 'static) -> Reply<T> {
    async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "unavailable")?
}

#[tauri::command]
async fn startup(app: AppHandle, hub: State<'_, Arc<Hub>>) -> Reply<StartInfo> {
    let hub = hub.inner().clone();
    worker(move || hub.reset()).await?;
    Ok(StartInfo {
        default_exists: mnemos_core::default_path().is_ok_and(|p| p.exists()),
        preferences: app
            .path()
            .app_config_dir()
            .ok()
            .and_then(|dir| preferences::read(&dir))
            .unwrap_or_default(),
    })
}

#[tauri::command]
async fn choose(
    window: WebviewWindow,
    hub: State<'_, Arc<Hub>>,
    kind: Selection,
) -> Reply<Option<PendingInfo>> {
    let hub = hub.inner().clone();
    worker(move || {
        let dialog = |title: &str| window.dialog().file().set_parent(&window).set_title(title);
        let choice = match kind {
            Selection::OpenDefault => Choice::Default { create: false },
            Selection::NewDefault => Choice::Default { create: true },
            Selection::Open => {
                let Some(file) = dialog("Open encrypted vault").blocking_pick_file() else {
                    return Ok(None);
                };
                Choice::Open(file.into_path().map_err(|_| "location")?)
            }
            Selection::New => {
                let Some(file) = dialog("Create encrypted vault")
                    .set_file_name("new.vault")
                    .blocking_save_file()
                else {
                    return Ok(None);
                };
                Choice::New(file.into_path().map_err(|_| "location")?)
            }
            Selection::Restore => {
                let Some(source) = dialog("Choose encrypted backup").blocking_pick_file() else {
                    return Ok(None);
                };
                let Some(target) = dialog("Restore to a new vault")
                    .set_file_name("restored.vault")
                    .blocking_save_file()
                else {
                    return Ok(None);
                };
                Choice::Restore {
                    from: source.into_path().map_err(|_| "location")?,
                    to: target.into_path().map_err(|_| "location")?,
                }
            }
            Selection::Incognito => Choice::Incognito,
        };
        hub.choose(choice).map(Some)
    })
    .await
}

#[tauri::command]
async fn unlock(
    hub: State<'_, Arc<Hub>>,
    selection: u64,
    phrase: String,
    minutes: u8,
) -> Reply<SessionInfo> {
    let hub = hub.inner().clone();
    let phrase = Zeroizing::new(phrase);
    worker(move || hub.unlock(selection, &phrase, minutes)).await
}

#[tauri::command]
async fn lock(hub: State<'_, Arc<Hub>>, id: u64) -> Reply<()> {
    let hub = hub.inner().clone();
    worker(move || hub.lock(id)).await
}

#[tauri::command]
async fn activity(hub: State<'_, Arc<Hub>>, id: u64, minutes: u8) -> Reply<()> {
    let hub = hub.inner().clone();
    worker(move || hub.activity(id, minutes)).await
}

#[tauri::command]
async fn save_preferences(
    app: AppHandle,
    hub: State<'_, Arc<Hub>>,
    id: u64,
    preferences: Preferences,
) -> Reply<()> {
    let hub = hub.inner().clone();
    let dir = app.path().app_config_dir().map_err(|_| "settings")?;
    worker(move || {
        hub.with_session(id, |_, incognito| {
            if incognito {
                return Err("incognito");
            }
            preferences::save(&dir, preferences)
        })
    })
    .await
}

#[tauri::command]
async fn operate(hub: State<'_, Arc<Hub>>, id: u64, request: Value) -> Reply<Value> {
    let hub = hub.inner().clone();
    worker(move || {
        let request = Request::validate(request)?;
        hub.with_session(id, |vault, _| {
            vault.execute(request).map_err(|_| "operation")
        })
    })
    .await
}

#[tauri::command]
async fn transfer(
    window: WebviewWindow,
    hub: State<'_, Arc<Hub>>,
    id: u64,
    request: Value,
) -> Reply<Option<Value>> {
    let hub = hub.inner().clone();
    worker(move || {
        let transfer = Transfer::validate(request)?;
        hub.with_session(id, |_, incognito| transfer.permitted(incognito))?;
        let request = transfer.collect(|prompt| {
            use Prompt::*;
            let dialog = window.dialog().file().set_parent(&window);
            let selected = match prompt {
                Import => dialog.set_title("Import into Mnemos").blocking_pick_file(),
                Backup => dialog
                    .set_title("Save new encrypted backup")
                    .set_file_name("mnemos-backup.vault")
                    .blocking_save_file(),
                Json => dialog
                    .set_title("Save unencrypted conversations")
                    .set_file_name("conversations.json")
                    .blocking_save_file(),
                Extract => dialog
                    .set_title("Save file outside encrypted storage")
                    .blocking_save_file(),
                Package => dialog
                    .set_title("Choose a portable Mnemos ZIP")
                    .blocking_pick_file(),
                Base => dialog
                    .set_title("Choose the full base ZIP")
                    .blocking_pick_file(),
                Delta => dialog
                    .set_title("Choose the incremental ZIP")
                    .blocking_pick_file(),
                SavePackage => dialog
                    .set_title("Save unencrypted package")
                    .set_file_name("mnemos-package.zip")
                    .blocking_save_file(),
                SaveDelta => dialog
                    .set_title("Save unencrypted incremental package")
                    .set_file_name("mnemos-incremental.zip")
                    .blocking_save_file(),
                OriginalsFolder => dialog
                    .set_title("Choose a folder to check for matching originals")
                    .blocking_pick_folder(),
                SaveVolumes => dialog
                    .set_title("Choose where to create Mnemos-Volumes")
                    .blocking_pick_folder(),
                VolumesFolder => dialog
                    .set_title("Choose the folder containing volumes.json")
                    .blocking_pick_folder(),
                SaveJoined => dialog
                    .set_title("Save the reassembled unencrypted package")
                    .set_file_name("mnemos-joined.zip")
                    .blocking_save_file(),
            };
            selected
                .map(|file| file.into_path().map_err(|_| "location"))
                .transpose()
        })?;
        let Some(request) = request else {
            return Ok(None);
        };
        hub.with_session(id, |vault, _| {
            vault.execute(request).map(Some).map_err(|_| "transfer")
        })
    })
    .await
}

#[tauri::command]
async fn local(
    window: WebviewWindow,
    hub: State<'_, Arc<Hub>>,
    id: u64,
    request: Value,
) -> Reply<Value> {
    #[cfg(feature = "local-ai")]
    {
        use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
        let hub = hub.inner().clone();
        worker(move || {
            local_ai::dispatch(&hub, id, request, |confirmation| {
                let (message, yes, no) = confirmation.labels();
                window
                    .dialog()
                    .message(message)
                    .parent(&window)
                    .title("Mnemos · Ollama")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom(yes.into(), no.into()))
                    .blocking_show()
            })
        })
        .await
    }
    #[cfg(not(feature = "local-ai"))]
    {
        let _ = (window, hub, id, request);
        Err("disabled")
    }
}

fn main() {
    let hub = Arc::new(Hub::default());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(hub.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("vault-lock".into())
                .spawn(move || {
                    while let Ok(id) = hub.wait_for_lock() {
                        let _ = handle.emit_to("main", "vault-locked", id);
                    }
                })?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup,
            choose,
            unlock,
            lock,
            activity,
            operate,
            transfer,
            save_preferences,
            local,
        ])
        .run(tauri::generate_context!())
        .expect("Unable to open the Mnemos window");
}
