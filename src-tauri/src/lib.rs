use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};
use tauri::async_runtime::Mutex;
use tauri::{Manager, State};
use wgss_kernel_api::{Message, Snapshot};
use wgss_kernel_lab::{builtins, profile};
use wgss_wasm::{Catalog, Runtime as Session, Versions};

type Slot = Mutex<Option<Session>>;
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
    Catalog::open(
        &root.join(if smoke() { "smoke-plugins" } else { "plugins" }),
        builtins(),
    )
    .map_err(error)
}
#[tauri::command]
async fn install_plugin(
    app: tauri::AppHandle,
    slot: State<'_, Slot>,
    request: tauri::ipc::Request<'_>,
) -> Reply {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(error("expected ZIP bytes"));
    };
    let _guard = slot.lock().await;
    catalog(&app)?.install(bytes).map_err(error)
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
async fn list_modules(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let live = slot.lock().await;
    let modules = catalog(&app)?.list();
    Ok(
        json!({"smoke":smoke(),"available":modules,"session":live.as_ref().map(|s|json!({
        "panels":s.panels(), "bindings":s.bindings(), "unavailable":s.unavailable(),
        "versions":s.versions(),"enabled":s.enabled(),"completed_step":s.completed().to_string(),"fault":s.fault()
        }))}),
    )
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
fn replace(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
fn path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, Value> {
    Ok(app.path().app_data_dir().map_err(error)?.join(if smoke() {
        "smoke.json"
    } else {
        "session.json"
    }))
}
#[tauri::command]
async fn save_session(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let mut live = slot.lock().await;
    let snapshot = current(&mut live)?.snapshot().map_err(|e| json!(e))?;
    let data = serde_json::to_vec(&snapshot).map_err(error)?;
    replace(&path(&app)?, |file| file.write_all(&data)).map_err(error)?;
    Ok(json!("saved"))
}
#[tauri::command]
async fn load_session(app: tauri::AppHandle, slot: State<'_, Slot>) -> Reply {
    let mut live = slot.lock().await;
    let data = fs::read(path(&app)?).map_err(error)?;
    let candidate: Snapshot = serde_json::from_slice(&data).map_err(error)?;
    *live = Some(catalog(&app)?.restore(candidate).map_err(error)?);
    Ok(json!("loaded"))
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
    let status = fs::read_to_string("/proc/self/status").map_err(error)?;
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
        .invoke_handler(tauri::generate_handler![
            install_plugin,
            create_session,
            list_modules,
            panel_call,
            dispatch,
            query,
            step,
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
#[test]
fn failed_write_keeps_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("session.json");
    replace(&p, |f| f.write_all(b"old")).unwrap();
    assert!(
        replace(&p, |f| {
            f.write_all(b"partial")?;
            Err(std::io::Error::other("disk full"))
        })
        .is_err()
    );
    assert_eq!(fs::read(p).unwrap(), b"old");
}
