use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use tauri::async_runtime::Mutex;
use tauri::{Manager, State};
use wgss_kernel_api::Message;
use wgss_kernel_lab::checkpoint;
use wgss_kernel_lab::{builtins, profile};
use wgss_wasm::{Catalog, Runtime as Session, Versions};

type Slot = Mutex<Option<Session>>;
type Inventory = std::sync::Mutex<Option<Vec<Value>>>;
type Reply = Result<Value, Value>;
fn error(e: impl std::fmt::Display) -> Value {
    json!({"reason":e.to_string()})
}
fn current(slot: &mut Option<Session>) -> Result<&mut Session, Value> {
    slot.as_mut().ok_or_else(|| error("no session"))
}

// All commands run on Tauri's async runtime and keep the lock through file I/O
// and candidate replacement. Never hold a guard over an await point.
fn catalog(app: &tauri::AppHandle) -> Result<Catalog, Value> {
    let root = app.path().app_data_dir().map_err(error)?;
    open_catalog(&root, smoke())
}
fn open_catalog(root: &std::path::Path, test_mode: bool) -> Result<Catalog, Value> {
    Catalog::open(
        &root.join(if test_mode {
            "smoke-plugins"
        } else {
            "plugins"
        }),
        if test_mode { builtins() } else { vec![] },
    )
    .map_err(error)
}
#[tauri::command]
async fn install_plugin(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    inventory: State<'_, Inventory>,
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
    let mut installed = catalog(&app)?;
    let identity = installed.install(bytes).map_err(error)?;
    *inventory.lock().map_err(error)? = Some(installed.list());
    Ok(identity)
}
#[tauri::command]
async fn create_session(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    versions: Versions,
    config: std::collections::BTreeMap<String, Value>,
    update_order: Vec<String>,
    providers: Option<std::collections::BTreeMap<String, String>>,
) -> Reply {
    let mut live = slot.lock().await;
    let mut p = profile(false);
    p.config = config;
    p.update_order = update_order;
    p.providers = providers.unwrap_or_default();
    *live = Some(catalog(&app)?.create(p, &versions).map_err(error)?);
    Ok(json!("created"))
}
#[tauri::command]
async fn list_modules(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    inventory: State<'_, Inventory>,
) -> Reply {
    let live = slot.lock().await;
    // Avoid reopening all archives on each frontend refresh. New and restored
    // sessions still verify the packages on disk before replacing the live slot.
    let mut cached = inventory.lock().map_err(error)?;
    static BUNDLE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    if cached.is_none() || BUNDLE.get().is_none() {
        let mut installed = catalog(&app)?;
        BUNDLE.get_or_init(|| {
            if smoke() {
                return None;
            }
            wgss_kernel_lab::official::install(&mut installed)
                .err()
                .map(|e| e.to_string())
        });
        *cached = Some(installed.list());
    }
    let bundle_error = BUNDLE.get().unwrap();
    let modules = cached.as_ref().unwrap();
    Ok(
        json!({"bundleError":bundle_error,"smoke":smoke(),"available":modules,"session":live.as_ref().map(|s|json!({
        "panels":s.panels(), "bindings":s.bindings(), "unavailable":s.unavailable(),
        "versions":s.versions(),"enabled":s.enabled(),"completed_step":s.completed().to_string(),"fault":s.fault()
        }))}),
    )
}
#[tauri::command]
async fn read_ui_layout(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    id: String,
    version: String,
) -> Reply {
    let _guard = slot.lock().await;
    let installed = catalog(&app)?;
    let bytes = installed
        .display_definition(&id, &version, "data/ui.layout.json")
        .map_err(error)?;
    if bytes.len() > 16384 {
        return Err(error("layout exceeds 16 KiB"));
    }
    serde_json::from_slice(bytes).map_err(error)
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
fn save_path(app: &tauri::AppHandle, index: usize) -> Result<std::path::PathBuf, Value> {
    let prefix = if smoke() { "smoke" } else { "session" };
    let file = match index {
        1 => format!("{prefix}.json"),
        2..=3 => format!("{prefix}-{index}.json"),
        _ => return Err(error("invalid save slot")),
    };
    Ok(app.path().app_data_dir().map_err(error)?.join(file))
}

#[tauri::command]
async fn list_saves(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let _guard = slot.lock().await;
    let mut dates = vec![];
    for index in 1..=3 {
        let file = save_path(&app, index)?;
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
    checkpoint::save(current(&mut live)?, &save_path(&app, index.unwrap_or(1))?)
        .map_err(|e| error(format!("{e:#}")))?;
    Ok(json!("saved"))
}
#[tauri::command]
async fn load_session(app: tauri::AppHandle, slot: State<'_, Slot>, index: Option<usize>) -> Reply {
    let mut live = slot.lock().await;
    *live = Some(
        checkpoint::load(&catalog(&app)?, &save_path(&app, index.unwrap_or(1))?)
            .map_err(|e| error(format!("{e:#}")))?,
    );
    Ok(json!("loaded"))
}
#[tauri::command]
fn exit_game(app: tauri::AppHandle) {
    app.exit(0);
}
#[tauri::command]
async fn close_session(slot: State<'_, Slot>) -> Reply {
    *slot.lock().await = None;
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
            read_display_resource,
            read_ui_layout,
            create_session,
            list_modules,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_catalog_contains_only_official_packages_on_first_launch() {
        let root = tempfile::tempdir().unwrap();
        let mut catalog = open_catalog(root.path(), false).unwrap();
        assert!(catalog.list().is_empty());
        wgss_kernel_lab::official::install(&mut catalog).unwrap();
        let packages = open_catalog(root.path(), false).unwrap().list();
        assert_eq!(packages.len(), 8);
        assert!(
            packages
                .iter()
                .all(|p| p["tag"].is_string() && p["tag"] != "其他")
        );
        assert!(
            packages
                .iter()
                .any(|p| p["id"] == "official.ui.classic" && p["tag"] == "界面")
        );
        let layout = catalog
            .display_definition("official.ui.classic", "1.0.0", "data/ui.layout.json")
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(layout).unwrap()["schema"],
            1
        );
        assert!(
            catalog
                .display_definition("official.map.earth", "3.1.0", "data/geography.json")
                .is_err()
        );
        assert!(
            catalog
                .display_definition("official.ui.classic", "1.0.1", "data/ui.layout.json")
                .is_err()
        );
        assert!(
            packages
                .iter()
                .all(|m| m["id"].as_str().unwrap().starts_with("official."))
        );
        assert_eq!(open_catalog(root.path(), true).unwrap().list().len(), 2);
    }
}
