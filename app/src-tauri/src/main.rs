//! ChainTrail desktop app: a Tauri window around the UI in `app/ui`.
//!
//! Every command maps one-to-one onto `ct_service::AppService`, with the same names and
//! request/response shapes as `chaintrail serve`. Commands take one argument named `req`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod links;
mod open_check;
mod runs;

use ct_service::connect::{AccountConnectRequest, ConnectRequest, ConnectView};
use ct_service::fault::{caught, caught_now};
use ct_service::progress::{PROGRESS_EVERY, ProgressPump};
use ct_service::views::*;
use ct_service::{AppService, ServiceConfig, ServiceError};
use serde::Deserialize;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use open_check::OpenCheck;
use runs::{TraceRuns, suggested_name};

/// Request naming a running trace.
#[derive(Debug, Deserialize)]
struct TraceIdRequest {
    id: String,
}

/// Request type for commands without parameters.
#[derive(Debug, Default, Deserialize)]
struct Empty {}

/// Sends a running trace's progress to the page as `trace_progress` events (`TraceProgress`,
/// with the trace's id): the latest at most every `PROGRESS_EVERY`, also while a slow request
/// runs. Stops when dropped, at the end of the command.
fn progress_events(app: tauri::AppHandle) -> ProgressPump {
    ProgressPump::start(PROGRESS_EVERY, move |p: TraceProgress| {
        let _ = app.emit("trace_progress", p);
    })
}

type Res<T> = Result<T, ServiceError>;

#[tauri::command]
fn status(service: State<'_, AppService>, req: Empty) -> Res<StatusView> {
    let _ = req;
    caught_now(|| Ok(service.status()))
}

#[tauri::command]
async fn resolve(service: State<'_, AppService>, req: ResolveRequest) -> Res<ResolveView> {
    caught(service.resolve(req)).await
}

/// Reads one transaction and, when asked to save, writes the user's labels (ADR-0050).
#[tauri::command]
async fn label_from_withdrawal(
    service: State<'_, AppService>,
    req: WithdrawalSeedRequest,
) -> Res<WithdrawalSeedView> {
    caught(service.label_from_withdrawal(req)).await
}

#[tauri::command]
async fn account_tx(service: State<'_, AppService>, req: AccountTxRequest) -> Res<AccountTxView> {
    caught(service.account_tx(req)).await
}

#[tauri::command]
async fn account_address(
    service: State<'_, AppService>,
    req: AccountAddressRequest,
) -> Res<AccountAddressView> {
    caught(service.account_address(req)).await
}

#[tauri::command]
async fn account_facts(
    service: State<'_, AppService>,
    req: AccountPlaceRequest,
) -> Res<AccountSummaryView> {
    caught(service.account_facts(req)).await
}

#[tauri::command]
async fn account_whose(
    service: State<'_, AppService>,
    req: AccountPlaceRequest,
) -> Res<Option<WhoseView>> {
    caught(service.account_whose(req)).await
}

#[tauri::command]
async fn account_holdings(
    service: State<'_, AppService>,
    req: AccountPlaceRequest,
) -> Res<AccountHoldingsView> {
    caught(service.account_holdings(req)).await
}

#[tauri::command]
async fn watch_list(service: State<'_, AppService>) -> Res<WatchView> {
    caught(async { service.watch_list() }).await
}

#[tauri::command]
async fn watch_add(service: State<'_, AppService>, req: WatchPlace) -> Res<WatchView> {
    caught(service.watch_add(req)).await
}

#[tauri::command]
async fn watch_remove(service: State<'_, AppService>, req: WatchPlace) -> Res<WatchView> {
    caught(async { service.watch_remove(req) }).await
}

#[tauri::command]
async fn watch_seen(service: State<'_, AppService>) -> Res<WatchView> {
    caught(async { service.watch_seen() }).await
}

/// Checks the watched wallets that are due; money that left one makes the program's icon ask for
/// attention, as its window may be behind others.
#[tauri::command]
async fn watch_check(
    window: tauri::WebviewWindow,
    service: State<'_, AppService>,
    req: WatchCheckRequest,
) -> Res<WatchView> {
    let view = caught(service.watch_check(req)).await?;
    if view.new > 0 {
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
    Ok(view)
}

#[tauri::command]
async fn coin_worth(service: State<'_, AppService>, req: WorthRequest) -> Res<Option<WorthView>> {
    caught(service.coin_worth(req)).await
}

#[tauri::command]
async fn btc_address(service: State<'_, AppService>, req: AddressRequest) -> Res<AddressView> {
    caught(service.btc_address(req)).await
}

#[tauri::command]
async fn btc_connect(
    app: tauri::AppHandle,
    service: State<'_, AppService>,
    runs: State<'_, TraceRuns>,
    req: ConnectRequest,
    id: Option<String>,
) -> Res<ConnectView> {
    let registered = runs.start(id.clone());
    let stop = registered.stop_flag();
    let events = progress_events(app);
    caught(service.btc_connect(
        req,
        &mut |p: ct_trace::Progress| events.put(TraceProgress::new(id.clone(), &p)),
        &stop,
    ))
    .await
}

#[tauri::command]
async fn account_connect(
    app: tauri::AppHandle,
    service: State<'_, AppService>,
    runs: State<'_, TraceRuns>,
    req: AccountConnectRequest,
    id: Option<String>,
) -> Res<ConnectView> {
    let registered = runs.start(id.clone());
    let stop = registered.stop_flag();
    let events = progress_events(app);
    caught(service.account_connect(
        req,
        &mut |p: ct_trace::Progress| events.put(TraceProgress::new(id.clone(), &p)),
        &stop,
    ))
    .await
}

#[tauri::command]
async fn btc_tx(service: State<'_, AppService>, req: TxRequest) -> Res<TxView> {
    caught(service.btc_tx(req)).await
}

#[tauri::command]
async fn btc_trace(
    app: tauri::AppHandle,
    service: State<'_, AppService>,
    runs: State<'_, TraceRuns>,
    req: TraceRequest,
    id: Option<String>,
) -> Res<TraceView> {
    // A Stop that arrived before this command is honoured; the entry goes when it ends.
    let registered = runs.start(id.clone());
    let stop = registered.stop_flag();
    let events = progress_events(app);
    caught(service.btc_trace_stoppable(
        req,
        &mut |p: ct_trace::Progress| events.put(TraceProgress::new(id.clone(), &p)),
        &stop,
    ))
    .await
}

#[tauri::command]
async fn btc_trace_recall(
    service: State<'_, AppService>,
    req: TraceRequest,
) -> Res<Option<TraceView>> {
    caught_now(|| Ok(service.btc_trace_recall(req)))
}

#[tauri::command]
async fn account_trace_recall(
    service: State<'_, AppService>,
    req: AccountTraceRequest,
) -> Res<Option<AccountTraceView>> {
    caught_now(|| Ok(service.account_trace_recall(req)))
}

#[tauri::command]
async fn account_trace(
    app: tauri::AppHandle,
    service: State<'_, AppService>,
    runs: State<'_, TraceRuns>,
    req: AccountTraceRequest,
    id: Option<String>,
) -> Res<AccountTraceView> {
    // A Stop that arrived before this command is honoured; the entry goes when it ends.
    let registered = runs.start(id.clone());
    let stop = registered.stop_flag();
    let events = progress_events(app);
    caught(service.account_trace_stoppable(
        req,
        &mut |p: ct_trace::Progress| events.put(TraceProgress::new(id.clone(), &p)),
        &stop,
    ))
    .await
}

/// Check every fact a trace read against independent sources (ADR-0016): progress events
/// and Stop as for a trace.
#[tauri::command]
async fn verify_trace(
    app: tauri::AppHandle,
    service: State<'_, AppService>,
    runs: State<'_, TraceRuns>,
    req: ct_service::views::VerifyRequest,
    id: Option<String>,
) -> Res<ct_service::views::VerificationView> {
    // A Stop that arrived before this command is honoured; the entry goes when it ends.
    let registered = runs.start(id.clone());
    let stop = registered.stop_flag();
    // The kind of fact checked now reaches the page with the latest count, within
    // `PROGRESS_EVERY`: the page says what it waits on.
    let events = progress_events(app);
    caught(service.verify_trace(
        req,
        &mut |p: ct_trace::Progress| events.put(TraceProgress::new(id.clone(), &p)),
        &stop,
    ))
    .await
}

/// The settings, without the keys themselves.
#[tauri::command]
fn settings_get(
    service: State<'_, AppService>,
    req: Empty,
) -> Res<ct_service::views::SettingsView> {
    let _ = req;
    caught_now(|| Ok(service.settings_get()))
}

/// Save (after Infura accepts it) or remove the Infura key.
#[tauri::command]
async fn settings_set_infura_key(
    service: State<'_, AppService>,
    req: ct_service::views::SetInfuraKeyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught(service.settings_set_infura_key(req)).await
}

#[tauri::command]
async fn settings_set_alchemy_key(
    service: State<'_, AppService>,
    req: ct_service::views::SetAlchemyKeyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught(service.settings_set_alchemy_key(req)).await
}

#[tauri::command]
async fn settings_set_trongrid_key(
    service: State<'_, AppService>,
    req: ct_service::views::SetTronKeyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught(service.settings_set_trongrid_key(req)).await
}

#[tauri::command]
async fn settings_set_fastnear_key(
    service: State<'_, AppService>,
    req: ct_service::views::SetFastNearKeyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught(service.settings_set_fastnear_key(req)).await
}

#[tauri::command]
async fn settings_set_blockscout_key(
    service: State<'_, AppService>,
    req: ct_service::views::SetBlockscoutKeyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught(service.settings_set_blockscout_key(req)).await
}

/// Save or remove the proxy (applies when the app starts again).
#[tauri::command]
fn settings_set_proxy(
    service: State<'_, AppService>,
    req: ct_service::views::SetProxyRequest,
) -> Res<ct_service::views::SettingsView> {
    caught_now(|| service.settings_set_proxy(req))
}

/// Set a settings file that cannot be read aside, and start with fresh settings.
#[tauri::command]
fn settings_set_aside(
    service: State<'_, AppService>,
    req: Empty,
) -> Res<ct_service::views::SettingsView> {
    let _ = req;
    caught_now(|| service.settings_set_aside())
}

/// Ask the keychain again for the saved keys: the system may show its own question meanwhile.
#[tauri::command]
async fn settings_open_keychain(
    app: tauri::AppHandle,
    req: Empty,
) -> Res<ct_service::views::SettingsView> {
    let _ = req;
    blocking(app, |s| s.settings_open_keychain()).await
}

/// Forget my data: the lookup cache and the log file are emptied; cases are kept.
#[tauri::command]
async fn data_forget(app: tauri::AppHandle, req: Empty) -> Res<ct_service::views::ForgetView> {
    let _ = req;
    blocking(app, |s| s.data_forget()).await
}

/// Stop a running trace: it ends early with what it found.
#[tauri::command]
fn trace_stop(runs: State<'_, TraceRuns>, req: TraceIdRequest) {
    runs.stop(req.id);
}

#[tauri::command]
fn label_lookup(service: State<'_, AppService>, req: LabelLookupRequest) -> Res<Vec<LabelView>> {
    caught_now(|| service.label_lookup(req))
}

#[tauri::command]
fn label_packs(service: State<'_, AppService>, req: Empty) -> Res<Vec<PackView>> {
    let _ = req;
    caught_now(|| Ok(service.label_packs()))
}

/// Runs service work that reads and writes files (and may wait for another window's lock)
/// on the blocking thread pool, so neither the window nor the async workers wait for it.
async fn blocking<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(&AppService) -> Res<T> + Send + 'static,
) -> Res<T> {
    tauri::async_runtime::spawn_blocking(move || caught_now(|| work(&app.state::<AppService>())))
        .await
        .map_err(|e| ServiceError::internal(format!("the request stopped unexpectedly: {e}")))?
}

/// Writes the user's labels and reloads every pack: off the main thread.
#[tauri::command]
async fn label_add(app: tauri::AppHandle, req: AddLabelRequest) -> Res<Vec<LabelView>> {
    blocking(app, move |s| s.label_add(req)).await
}

/// Removes one of the user's own labels and reloads every pack: off the main thread.
#[tauri::command]
async fn label_remove(app: tauri::AppHandle, req: RemoveLabelRequest) -> Res<Vec<LabelView>> {
    blocking(app, move |s| s.label_remove(req)).await
}

/// New labels between versions (ADR-0130): what is in use and when the app looks next.
#[tauri::command]
async fn label_update_status(app: tauri::AppHandle, req: Empty) -> Res<LabelUpdateView> {
    let _ = req;
    blocking(app, |s| Ok(s.label_update_status())).await
}

/// "Look for new labels now".
#[tauri::command]
async fn label_update_now(service: State<'_, AppService>, req: Empty) -> Res<LabelUpdateView> {
    let _ = req;
    caught(service.label_update_now()).await
}

/// The switch of the weekly look.
#[tauri::command]
async fn settings_label_updates(
    app: tauri::AppHandle,
    req: SetLabelUpdatesRequest,
) -> Res<LabelUpdateView> {
    blocking(app, move |s| s.settings_label_updates(req)).await
}

#[tauri::command]
async fn update_check(
    service: State<'_, AppService>,
    req: Empty,
) -> Res<ct_service::update::UpdateView> {
    let _ = req;
    caught(service.update_check()).await
}

/// The answers as received of a trace of this run, for its evidence bundle (ADR-0072).
#[tauri::command]
async fn trace_answers(
    app: tauri::AppHandle,
    req: ct_service::views::TraceAnswersRequest,
) -> Res<ct_service::views::TraceAnswersView> {
    blocking(app, move |s| s.trace_answers(req)).await
}

/// One digest to the OpenTimestamps calendars, on the user's press (ADR-0072).
#[tauri::command]
async fn timestamp_digest(
    service: State<'_, AppService>,
    req: ct_service::views::TimestampRequest,
) -> Res<ct_service::views::TimestampView> {
    caught(service.timestamp_digest(req)).await
}

#[tauri::command]
async fn update_ofac(service: State<'_, AppService>, req: Empty) -> Res<OfacUpdateView> {
    let _ = req;
    caught(service.update_ofac()).await
}

// Case files (ADR-0013). Run on the blocking pool, so reading and writing a large saved
// trace (or waiting for another window's lock) never holds up the window or other commands.
use ct_service::cases::{
    CaseActivityRequest, CaseActivityView, CaseAddTraceRequest, CaseAnnotateRequest,
    CaseBookmarkIdRequest, CaseBookmarkRequest, CaseCreateRequest, CaseExport, CaseFile,
    CaseFindingIdRequest, CaseExportRequest, CaseFindingRequest, CaseIdRequest, CaseImportRequest, CaseListView,
    CaseLogRequest, CasePictureAddRequest, CasePictureIdRequest, CasePictureUpdateRequest,
    CasePicturesOrderRequest, CaseSearchRequest, CaseSearchView, CaseTraceRequest, CaseTraceView,
    CaseUpdateRequest, CaseUpdateTraceRequest, CaseWorkspace, CaseWorkspaceRequest,
    PictureImageView,
};

#[tauri::command]
async fn case_list(app: tauri::AppHandle, req: Empty) -> Res<CaseListView> {
    let _ = req;
    blocking(app, |s| s.case_list()).await
}

#[tauri::command]
async fn case_create(app: tauri::AppHandle, req: CaseCreateRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_create(req)).await
}

#[tauri::command]
async fn case_get(app: tauri::AppHandle, req: CaseIdRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_get(req)).await
}

#[tauri::command]
async fn case_update(app: tauri::AppHandle, req: CaseUpdateRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_update(req)).await
}

#[tauri::command]
async fn case_delete(app: tauri::AppHandle, req: CaseIdRequest) -> Res<()> {
    blocking(app, move |s| s.case_delete(req)).await
}

#[tauri::command]
async fn case_add_trace(app: tauri::AppHandle, req: CaseAddTraceRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_add_trace(req)).await
}

#[tauri::command]
async fn case_trace(app: tauri::AppHandle, req: CaseTraceRequest) -> Res<CaseTraceView> {
    blocking(app, move |s| s.case_trace(req)).await
}

#[tauri::command]
async fn verify_recall(
    service: State<'_, AppService>,
    req: ct_service::views::VerifyRequest,
) -> Res<Option<ct_service::views::VerificationView>> {
    caught_now(|| Ok(service.verify_recall(req)))
}

#[tauri::command]
async fn verify_plan(
    app: tauri::AppHandle,
    req: ct_service::views::VerifyRequest,
) -> Res<ct_service::views::CheckPlanView> {
    blocking(app, move |s| s.verify_plan(req)).await
}

#[tauri::command]
async fn trace_evidence(
    app: tauri::AppHandle,
    req: ct_service::views::VerifyRequest,
) -> Res<ct_service::views::EvidenceTextView> {
    blocking(app, move |s| s.trace_evidence(req)).await
}

#[tauri::command]
async fn case_update_trace(app: tauri::AppHandle, req: CaseUpdateTraceRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_update_trace(req)).await
}

#[tauri::command]
async fn case_workspace(app: tauri::AppHandle, req: CaseIdRequest) -> Res<CaseWorkspace> {
    blocking(app, move |s| s.case_workspace(req)).await
}

#[tauri::command]
async fn case_set_workspace(
    app: tauri::AppHandle,
    req: CaseWorkspaceRequest,
) -> Res<CaseWorkspace> {
    blocking(app, move |s| s.case_set_workspace(req)).await
}

#[tauri::command]
async fn case_save_finding(app: tauri::AppHandle, req: CaseFindingRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_save_finding(req)).await
}

#[tauri::command]
async fn case_remove_finding(app: tauri::AppHandle, req: CaseFindingIdRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_remove_finding(req)).await
}

#[tauri::command]
async fn case_add_bookmark(app: tauri::AppHandle, req: CaseBookmarkRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_add_bookmark(req)).await
}

#[tauri::command]
async fn case_remove_bookmark(app: tauri::AppHandle, req: CaseBookmarkIdRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_remove_bookmark(req)).await
}

// A case's pictures (ADR-0075).
#[tauri::command]
async fn case_picture_add(app: tauri::AppHandle, req: CasePictureAddRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_picture_add(req)).await
}

#[tauri::command]
async fn case_picture_update(
    app: tauri::AppHandle,
    req: CasePictureUpdateRequest,
) -> Res<CaseFile> {
    blocking(app, move |s| s.case_picture_update(req)).await
}

#[tauri::command]
async fn case_pictures_order(
    app: tauri::AppHandle,
    req: CasePicturesOrderRequest,
) -> Res<CaseFile> {
    blocking(app, move |s| s.case_pictures_order(req)).await
}

#[tauri::command]
async fn case_picture_remove(app: tauri::AppHandle, req: CasePictureIdRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_picture_remove(req)).await
}

#[tauri::command]
async fn case_picture_image(
    app: tauri::AppHandle,
    req: CasePictureIdRequest,
) -> Res<PictureImageView> {
    blocking(app, move |s| s.case_picture_image(req)).await
}

#[tauri::command]
async fn case_activity(app: tauri::AppHandle, req: CaseActivityRequest) -> Res<CaseActivityView> {
    blocking(app, move |s| s.case_activity(req)).await
}

#[tauri::command]
async fn case_search(app: tauri::AppHandle, req: CaseSearchRequest) -> Res<CaseSearchView> {
    blocking(app, move |s| s.case_search(req)).await
}

#[tauri::command]
async fn case_log(app: tauri::AppHandle, req: CaseLogRequest) -> Res<()> {
    blocking(app, move |s| s.case_log(req)).await
}

#[tauri::command]
async fn case_remove_trace(app: tauri::AppHandle, req: CaseTraceRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_remove_trace(req)).await
}

#[tauri::command]
async fn case_annotate(app: tauri::AppHandle, req: CaseAnnotateRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_annotate(req)).await
}

#[tauri::command]
async fn case_export(app: tauri::AppHandle, req: CaseExportRequest) -> Res<CaseExport> {
    blocking(app, move |s| s.case_export(req)).await
}

#[tauri::command]
async fn case_import(app: tauri::AppHandle, req: CaseImportRequest) -> Res<CaseFile> {
    blocking(app, move |s| s.case_import(req)).await
}

/// An export to save: the suggested file name and its bytes.
#[derive(Debug, Deserialize)]
struct SaveRequest {
    name: String,
    bytes: Vec<u8>,
}

/// A case to export: its id and the suggested file name.
#[derive(Debug, Deserialize)]
struct CaseSaveRequest {
    id: String,
    name: String,
    #[serde(default)]
    without_about: bool,
}

/// Export a case to a file the investigator chooses (a save dialog, opening in Downloads).
/// Written here, so a large case never crosses to the page and back as bytes. Returns the
/// path written, or `None` if the dialog was cancelled.
#[tauri::command]
async fn save_case_export(
    app: tauri::AppHandle,
    req: CaseSaveRequest,
) -> Result<Option<String>, ServiceError> {
    let what = CaseExportRequest {
        id: req.id,
        without_about: req.without_about,
    };
    let json = blocking(app.clone(), move |s| {
        let bundle = s.case_export(what)?;
        serde_json::to_vec(&bundle).map_err(|e| ServiceError::internal(e.to_string()))
    })
    .await?;
    let name = suggested_name(&req.name, "chaintrail-case.json");
    let mut dialog = app
        .dialog()
        .file()
        .set_file_name(&name)
        .add_filter("JSON", &["json"]);
    if let Ok(dir) = app.path().download_dir() {
        dialog = dialog.set_directory(dir);
    }
    // The dialog waits for the investigator, and the write for the disk: on the blocking pool,
    // not on an async worker other commands need.
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, ServiceError> {
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = path
            .into_path()
            .map_err(|e| ServiceError::internal(e.to_string()))?;
        // Through a temporary file: a file already there is replaced whole or not at all.
        ct_service::write_export(&path, json).map_err(|e| {
            ServiceError::internal(format!(
                "could not save {}: {e}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ))
        })?;
        Ok(Some(ct_service::home_path(&path)))
    })
    .await
    .map_err(|e| ServiceError::internal(format!("the request stopped unexpectedly: {e}")))?
}

/// Save an export where the investigator chooses (a save dialog, opening in Downloads).
/// Returns the path written as it is shown (the home folder shortened), or `None` if the
/// dialog was cancelled.
#[tauri::command]
async fn save_export(app: tauri::AppHandle, req: SaveRequest) -> Result<Option<String>, String> {
    // Only a plain file name is suggested: the dialog decides the folder.
    let name = suggested_name(&req.name, "chaintrail-export");
    if let Some(check) = open_check::of(&app) {
        check.save(&name, &req.bytes)?;
        return Ok(Some(name));
    }
    let mut dialog = app.dialog().file().set_file_name(&name);
    if let Ok(dir) = app.path().download_dir() {
        dialog = dialog.set_directory(dir);
    }
    if let Some(ext) = std::path::Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
    {
        dialog = dialog.add_filter(ext.to_uppercase(), &[ext]);
    }
    // The dialog waits for the investigator, and the write for the disk: on the blocking pool,
    // not on an async worker other commands need.
    let bytes = req.bytes;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|e| e.to_string())?;
        ct_service::write_export(&path, &bytes).map_err(|e| {
            format!(
                "could not save {}: {e}",
                path.file_name().unwrap_or_default().to_string_lossy()
            )
        })?;
        Ok(Some(ct_service::home_path(&path)))
    })
    .await
    .map_err(|e| format!("the request stopped unexpectedly: {e}"))?
}

/// Warnings and errors go to `chaintrail.log` in the app's data folder (the window has no
/// console), so problems such as a data source falling back can be looked up later.
fn start_log(folder: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let dir = match folder {
        Some(folder) => folder.to_path_buf(),
        None => ct_store::app_data_dir()?,
    };
    ct_store::create_private_dir(&dir).ok()?;
    if folder.is_none() {
        ct_store::make_app_data_private();
    }
    let path = dir.join("chaintrail.log");
    // Kept small: moved aside at its size limit, one older file kept.
    let file =
        ct_service::logfile::RotatingLog::open(&path, ct_service::logfile::MAX_LOG_BYTES).ok()?;
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .with_target(false)
        .init();
    ct_service::fault::log_faults();
    Some(path)
}

fn main() {
    let check = OpenCheck::asked(std::env::args_os());
    let log = start_log(check.as_ref().map(OpenCheck::folder));
    let context = tauri::generate_context!();
    // The built-in address sets are a file among the installer's resources (ADR-0092): in the
    // program's folder on Windows, `Contents/Resources` on macOS, `/usr/lib/OpenChainTrail` from a
    // .deb or .rpm, inside the AppImage. Without a resource folder the labels look beside the
    // program, and say so plainly where they find nothing.
    if let Ok(dir) =
        tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default())
    {
        ct_labels::set_sets_folder(dir);
    }
    let config = match &check {
        Some(check) => check.config(),
        None => ServiceConfig {
            log_file: log.clone(),
            looks_by_itself: true,
            keychain: ct_service::keychain::system(),
            ..ServiceConfig::default()
        },
    };
    let service = match AppService::new(config) {
        Ok(s) => s,
        // Rare: a damaged cache or label file is worked around inside the service; a missing
        // or changed file of address sets (ADR-0092) is said here, in a message box.
        Err(e) => match check {
            Some(check) => check.end(Err(e.to_string())),
            None => could_not_start(&e.to_string(), log.as_deref()),
        },
    };
    let script = check.as_ref().map(|c| match c.prepare(&service) {
        Ok(script) => script,
        Err(why) => c.end(Err(why)),
    });
    let mut builder = tauri::Builder::default();
    if let Some(check) = &check {
        builder = builder.manage(check.clone());
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(service)
        .manage(TraceRuns::default())
        .setup(move |app| {
            if let Some(check) = open_check::of(app.handle()) {
                check.watch(app.handle());
            }
            // The window of `tauri.conf.json`, made here (`create: false` there) so that a link
            // out of the app opens in the system browser.
            let config = app.config().app.windows[0].clone();
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?;
            if let Some(script) = script {
                window = window.initialization_script(script);
            }
            window
                .on_navigation(|url| {
                    links::open_in_browser(url);
                    links::target(url) == links::Target::App
                })
                .on_new_window(|url, _| {
                    links::open_in_browser(&url);
                    tauri::webview::NewWindowResponse::Deny
                })
                .build()?;
            // The weekly look for new labels (ADR-0130), for as long as the app is open.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                handle.state::<AppService>().keep_labels_new().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            save_export,
            save_case_export,
            trace_stop,
            status,
            resolve,
            btc_address,
            btc_connect,
            account_connect,
            btc_tx,
            btc_trace,
            account_tx,
            account_address,
            account_facts,
            watch_list,
            watch_add,
            watch_remove,
            watch_seen,
            watch_check,
            account_whose,
            account_holdings,
            coin_worth,
            account_trace,
            btc_trace_recall,
            account_trace_recall,
            verify_trace,
            settings_get,
            settings_set_infura_key,
            settings_set_alchemy_key,
            settings_set_trongrid_key,
            settings_set_fastnear_key,
            settings_set_blockscout_key,
            settings_set_proxy,
            settings_set_aside,
            settings_open_keychain,
            data_forget,
            label_lookup,
            label_packs,
            label_add,
            label_remove,
            label_from_withdrawal,
            update_ofac,
            label_update_status,
            label_update_now,
            settings_label_updates,
            update_check,
            trace_answers,
            timestamp_digest,
            case_list,
            case_create,
            case_get,
            case_update,
            case_delete,
            case_add_trace,
            case_trace,
            trace_evidence,
            verify_recall,
            verify_plan,
            case_update_trace,
            case_remove_trace,
            case_save_finding,
            case_remove_finding,
            case_add_bookmark,
            case_remove_bookmark,
            case_picture_add,
            case_picture_update,
            case_pictures_order,
            case_picture_remove,
            case_picture_image,
            case_activity,
            case_search,
            case_log,
            case_workspace,
            case_set_workspace,
            case_annotate,
            case_export,
            case_import
        ])
        .run(context)
        .unwrap_or_else(|e| match check {
            Some(check) => check.end(Err(e.to_string())),
            None => could_not_start(&e.to_string(), log.as_deref()),
        });
}

/// The app cannot start (or its window cannot run): said in the log, on the terminal when
/// there is one, and in a message box, because an installed app has no terminal and would
/// otherwise just not appear. Then the program ends.
fn could_not_start(why: &str, log: Option<&std::path::Path>) -> ! {
    tracing::error!("OpenChainTrail could not start: {why}");
    let text = could_not_start_text(why, log);
    eprintln!("{text}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("OpenChainTrail")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    std::process::exit(1);
}

fn could_not_start_text(why: &str, log: Option<&std::path::Path>) -> String {
    format!(
        "OpenChainTrail could not start: {why}{}",
        log.map(|p| format!("\n\nDetails are in {}", ct_service::home_path(p)))
            .unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_start_up_message_names_the_reason_and_the_log() {
        let text = super::could_not_start_text(
            "no user data folder found",
            Some(std::path::Path::new("/data/chaintrail.log")),
        );
        assert!(text.starts_with("OpenChainTrail could not start: no user data folder found"));
        assert!(text.ends_with("Details are in /data/chaintrail.log"));
        assert_eq!(
            super::could_not_start_text("x", None),
            "OpenChainTrail could not start: x"
        );
    }
}
