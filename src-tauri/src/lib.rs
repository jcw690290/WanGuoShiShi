mod plugins;
mod sessions;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use plugins::{Installed, summary};
use serde_json::{Value, json};
use sessions::Sessions;
use std::collections::BTreeMap;
use tauri::async_runtime::Mutex;
use tauri::{Manager, State};
use wgss_kernel_api::Message;
use wgss_kernel_lab::checkpoint;
use wgss_wasm::{Runtime as Session, Versions};

type Slot = Mutex<Sessions>;
type Inventory = std::sync::Mutex<Option<Installed>>;
type Reply = Result<Value, Value>;
fn error(e: impl std::fmt::Display) -> Value {
    json!({"reason":e.to_string()})
}
fn current(slot: &mut Sessions) -> Result<&mut Session, Value> {
    slot.active.as_mut().ok_or_else(|| error("no session"))
}

// All commands take the session lock first, including package installation,
// candidate assembly and replacement. UI events reuse the parsed catalog.
// New and restored sessions verify package files on disk before opening.
fn with_plugins<T>(
    app: &tauri::AppHandle,
    refresh: bool,
    f: impl FnOnce(&mut Installed) -> Result<T, Value>,
) -> Result<T, Value> {
    let state = app.state::<Inventory>();
    let mut cached = state.lock().map_err(error)?;
    if refresh || cached.is_none() {
        let root = app.path().app_data_dir().map_err(error)?;
        *cached = Some(Installed::load(&root, smoke(), false)?);
    }
    f(cached.as_mut().unwrap())
}

#[tauri::command]
async fn install_plugin(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    request: tauri::ipc::Request<'_>,
) -> Reply {
    let decoded;
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.as_slice(),
        // Android's WebView only supports JSON requests to the Tauri host.
        tauri::ipc::InvokeBody::Json(body) => {
            let encoded = body["zipBase64"]
                .as_str()
                .ok_or_else(|| error("expected base64 ZIP bytes"))?;
            decoded = STANDARD.decode(encoded).map_err(error)?;
            &decoded
        }
    };
    let _guard = slot.lock().await;
    with_plugins(&app, true, |p| p.install(bytes))
}

#[tauri::command]
async fn remove_plugin(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    id: String,
    version: String,
) -> Reply {
    let live = slot.lock().await;
    with_plugins(&app, true, |p| {
        p.remove(&id, &version, live.using(&id, &version))
    })
}

#[tauri::command]
async fn restore_bundled(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    inventory: State<'_, Inventory>,
) -> Reply {
    let _guard = slot.lock().await;
    let root = app.path().app_data_dir().map_err(error)?;
    let installed = Installed::load(&root, smoke(), true)?;
    let failed = installed.bundle_error();
    *inventory.lock().map_err(error)? = Some(installed);
    match failed {
        Some(message) => Err(error(message)),
        None => Ok(json!("restored")),
    }
}

#[tauri::command]
async fn create_session(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    versions: Versions,
    config: BTreeMap<String, Value>,
    update_order: Vec<String>,
    providers: Option<BTreeMap<String, String>>,
    game: Option<bool>,
) -> Reply {
    let mut live = slot.lock().await;
    let game = if live.lab || smoke() {
        game
    } else {
        Some(true)
    };
    let candidate = with_plugins(&app, true, |p| {
        p.candidate(versions, config, update_order, providers, game)
    })?;
    live.active = Some(candidate);
    Ok(json!("created"))
}

#[tauri::command]
async fn validate_session(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    versions: Versions,
    config: BTreeMap<String, Value>,
    update_order: Vec<String>,
    providers: Option<BTreeMap<String, String>>,
    game: Option<bool>,
) -> Reply {
    let live = slot.lock().await;
    let game = if live.lab || smoke() {
        game
    } else {
        Some(true)
    };
    with_plugins(&app, true, |p| {
        let candidate = p.candidate(versions, config, update_order, providers, game)?;
        Ok(summary(&candidate))
    })
}

#[tauri::command]
async fn select_lab(slot: State<'_, Slot>, lab: bool) -> Result<(), Value> {
    slot.lock().await.switch(lab);
    Ok(())
}

#[tauri::command]
async fn list_modules(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let live = slot.lock().await;
    with_plugins(&app, false, |p| {
        Ok(json!({
            "bundleError": p.bundle_error(), "warnings": p.catalog.warnings(),
            "smoke": smoke(), "lab": live.lab, "available": p.available, "session": live.active.as_ref().map(summary)
        }))
    })
}

#[tauri::command]
async fn read_definition(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    id: String,
    version: String,
    path: String,
) -> Reply {
    let _guard = slot.lock().await;
    with_plugins(&app, false, |p| p.definition(&id, &version, &path))
}

#[tauri::command]
async fn ui_event(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    id: String,
    version: String,
    input: Value,
) -> Reply {
    let _guard = slot.lock().await;
    with_plugins(&app, false, |p| {
        p.catalog.ui_event(&id, &version, input).map_err(error)
    })
}

// Compatibility with pre-role standalone layout packages.
#[tauri::command]
async fn read_ui_layout(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    id: String,
    version: String,
) -> Reply {
    let _guard = slot.lock().await;
    with_plugins(&app, false, |p| {
        let bytes = p
            .catalog
            .display_definition(&id, &version, "data/ui.layout.json")
            .map_err(error)?;
        if bytes.len() > 16384 {
            return Err(error("layout exceeds 16 KiB"));
        }
        serde_json::from_slice(bytes).map_err(error)
    })
}
#[tauri::command]
async fn read_display_resource(slot: State<'_, Slot>, package: String, path: String) -> Reply {
    let mut live = slot.lock().await;
    let bytes = current(&mut live)?
        .display_resource(&package, &path)
        .map_err(error)?;
    // JSON also works on Android WebView.
    Ok(Value::String(STANDARD.encode(bytes)))
}
#[tauri::command]
async fn ui_report(slot: State<'_, Slot>, id: String) -> Reply {
    Ok(json!(
        current(&mut *slot.lock().await)?
            .ui_report(&id)
            .map_err(error)?
    ))
}
#[tauri::command]
async fn panel_call(slot: State<'_, Slot>, id: String, amount: Option<u32>) -> Reply {
    Ok(json!(
        current(&mut *slot.lock().await)?
            .panel_call(&id, amount)
            .map_err(error)?
    ))
}
#[tauri::command]
async fn dispatch(slot: State<'_, Slot>, message: Message) -> Reply {
    Ok(json!(current(&mut *slot.lock().await)?.dispatch(message)))
}
#[tauri::command]
async fn query(slot: State<'_, Slot>, message: Message) -> Reply {
    Ok(json!(current(&mut *slot.lock().await)?.query(message)))
}
#[tauri::command]
async fn step(slot: State<'_, Slot>, count: u32) -> Reply {
    if !(1..=1024).contains(&count) {
        return Err(error("count outside 1..1024"));
    }
    let mut live = slot.lock().await;
    let s = current(&mut live)?;
    for _ in 0..count {
        s.step().map_err(|e| json!(e))?;
    }
    Ok(json!({"completed_step":s.completed().to_string(),"notes":s.notes()}))
}
fn save_path(
    app: &tauri::AppHandle,
    live: &Sessions,
    index: usize,
    import: bool,
) -> Result<std::path::PathBuf, Value> {
    let file = live
        .filename(smoke(), index, import)
        .ok_or_else(|| error("invalid save slot"))?;
    Ok(app.path().app_data_dir().map_err(error)?.join(file))
}

#[tauri::command]
async fn list_saves(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let live = slot.lock().await;
    let mut dates = vec![];
    for index in 1..=3 {
        let file = save_path(&app, &live, index, false)?;
        dates.push(match std::fs::metadata(file) {
            Ok(meta) => json!(
                meta.modified()
                    .map_err(error)?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(error)?
                    .as_millis()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(error(e)),
        });
    }
    Ok(json!(dates))
}

#[tauri::command]
async fn save_session(app: tauri::AppHandle, slot: State<'_, Slot>, index: Option<usize>) -> Reply {
    let mut live = slot.lock().await;
    let path = save_path(&app, &live, index.unwrap_or(1), false)?;
    checkpoint::save(current(&mut live)?, &path).map_err(|e| error(format!("{e:#}")))?;
    Ok(json!("saved"))
}
#[tauri::command]
async fn load_session(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    index: Option<usize>,
    import_legacy: Option<bool>,
) -> Reply {
    let mut live = slot.lock().await;
    let path = save_path(
        &app,
        &live,
        index.unwrap_or(1),
        import_legacy.unwrap_or(false),
    )?;
    live.active = Some(with_plugins(&app, true, |p| {
        checkpoint::load(&p.catalog, &path).map_err(|e| error(format!("{e:#}")))
    })?);
    Ok(json!("loaded"))
}
#[tauri::command]
fn exit_game(app: tauri::AppHandle) {
    app.exit(0);
}
#[tauri::command]
async fn close_session(slot: State<'_, Slot>) -> Reply {
    slot.lock().await.active = None;
    Ok(json!("closed"))
}
#[tauri::command]
async fn bench_status(slot: State<'_, Slot>) -> Reply {
    if !smoke() {
        return Err(error("not in smoke mode"));
    }
    let mut live = slot.lock().await;
    let session = current(&mut live)?;
    let snapshot = session.snapshot().map_err(|e| json!(e))?;
    let status = std::fs::read_to_string("/proc/self/status").map_err(error)?;
    let rss = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .ok_or_else(|| error("missing Linux VmHWM"))?;
    Ok(
        json!({"digest":wgss_kernel_lab::canonical_hash(snapshot).map_err(error)?,"usage":session.usage(),"rss":rss}),
    )
}
fn smoke() -> bool {
    cfg!(any(debug_assertions, feature = "bench-smoke"))
        && std::env::var("WGSS_SMOKE").as_deref() == Ok("1")
}
// Test-only fixture bytes, selected by the test process, never by the WebView.
#[tauri::command]
fn smoke_packages() -> Result<Vec<Vec<u8>>, Value> {
    if !smoke() {
        return Err(error("not in smoke mode"));
    }
    let Some(paths) = std::env::var_os("WGSS_SMOKE_PACKAGES") else {
        return Ok(vec![]);
    };
    std::env::split_paths(&paths)
        .map(|p| wgss_wasm::read_package(&p).map_err(error))
        .collect()
}
#[tauri::command]
fn smoke_result(app: tauri::AppHandle, passed: bool, report: String) {
    if smoke() {
        println!("IPC smoke {passed}: {report}");
        app.exit(if passed { 0 } else { 1 });
    }
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Slot::default())
        .manage(Inventory::default())
        .invoke_handler(tauri::generate_handler![
            install_plugin,
            remove_plugin,
            restore_bundled,
            read_definition,
            ui_event,
            validate_session,
            read_display_resource,
            read_ui_layout,
            create_session,
            select_lab,
            list_modules,
            ui_report,
            panel_call,
            dispatch,
            query,
            step,
            exit_game,
            list_saves,
            save_session,
            load_session,
            close_session,
            bench_status,
            smoke_packages,
            smoke_result
        ])
        .run(tauri::generate_context!())
        .expect("Tauri host failed");
}
