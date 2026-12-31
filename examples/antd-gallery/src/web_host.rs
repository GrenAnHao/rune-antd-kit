//! Pure Safe Rust Web `DesktopHost` (`#[cfg(target_arch = "wasm32")]`):
//! - File picker (`request_files`): Rune's native `<input type="file">` bridge (`Tx::pick_file` /
//!   `Tx::pick_files`) with real `FileHandle` metadata (`name`, `size`, `type`).
//! - Folder picker (`request_folder`): real `<input type="file" webkitdirectory multiple>` bridge
//!   delivering `webkitRelativePath || name` and byte sizes back via `Waker` + `AppSpec::poll`.
//! - Drag-and-drop (`attach_file_drop`): Rune's HTML5 `dragenter`/`dragover`/`dragleave`/`drop`
//!   bridge (`El::on_drop_file_handles` + `El::accepts_extensions`) plus an idempotent `window`
//!   `dragover`/`drop` `preventDefault()` safety net so dropping files never navigates away.
//! - Clipboard paste (`attach_root_paste`): Rune's `El::on_paste_content` plus an idempotent
//!   `window` `paste` listener capturing `clipboardData.files` when unhandled elsewhere.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use antd_rune::prelude::*;
use rune::{El, FileDialogOptions as RuneFileDialogOptions, FileHandle, Pixels, Tx, Waker};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::state::GalleryState;

#[wasm_bindgen(inline_js = "
let _antdWindowDropGuard = false;
export function installAntdWindowDropGuard() {
    if (_antdWindowDropGuard || typeof window === 'undefined') return;
    _antdWindowDropGuard = true;
    const hasFiles = ev => {
        const dt = ev && ev.dataTransfer;
        if (!dt) return false;
        if (dt.types && Array.from(dt.types).includes('Files')) return true;
        return !!(dt.files && dt.files.length > 0);
    };
    window.addEventListener('dragenter', ev => {
        if (hasFiles(ev)) {
            ev.preventDefault();
        }
    }, false);
    window.addEventListener('dragover', ev => {
        if (hasFiles(ev)) {
            ev.preventDefault();
        }
    }, false);
    window.addEventListener('drop', ev => {
        if (hasFiles(ev)) {
            ev.preventDefault();
        }
    }, false);
}

export function openAntdFolderPicker(title, onDone) {
    if (typeof document === 'undefined' || !document.createElement) {
        onDone('');
        return;
    }
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.setAttribute('webkitdirectory', '');
    input.setAttribute('directory', '');
    input.setAttribute('aria-label', title || 'Choose folder');
    input.style.cssText = 'position:fixed;left:-9999px;top:-9999px;width:1px;height:1px;opacity:0;pointer-events:none;';
    document.body?.append?.(input);
    let settled = false;
    let focusTimer = 0;
    const cleanup = () => {
        if (focusTimer) { clearTimeout(focusTimer); focusTimer = 0; }
        if (typeof window !== 'undefined') window.removeEventListener('focus', onFocus);
        input.remove?.();
    };
    const finish = payload => {
        if (settled) return;
        settled = true;
        cleanup();
        onDone(payload);
    };
    const onFocus = () => {
        if (settled) return;
        if (focusTimer) clearTimeout(focusTimer);
        focusTimer = setTimeout(() => {
            focusTimer = 0;
            if (!settled && !(input.files && input.files.length)) finish('');
        }, 350);
    };
    input.addEventListener('change', () => {
        const list = Array.from(input.files || []);
        if (!list.length) {
            finish('');
            return;
        }
        const entries = list.map(f => ({
            name: f.webkitRelativePath || f.name || '',
            size: typeof f.size === 'number' ? f.size : 0,
            type: typeof f.type === 'string' ? f.type : '',
        }));
        finish(JSON.stringify(entries));
    });
    input.addEventListener('cancel', () => finish(''));
    if (typeof window !== 'undefined') window.addEventListener('focus', onFocus);
    try {
        input.click();
    } catch {
        finish('');
    }
}

export function installAntdWindowPasteFiles(onFiles) {
    if (typeof window === 'undefined') return null;
    const handler = ev => {
        if (!ev || ev.defaultPrevented) return;
        const dt = ev.clipboardData;
        if (!dt) return;
        const out = [];
        if (dt.files && dt.files.length > 0) {
            for (const f of Array.from(dt.files)) {
                out.push({
                    name: f.name || 'pasted-file',
                    size: typeof f.size === 'number' ? f.size : 0,
                    type: typeof f.type === 'string' ? f.type : '',
                });
            }
        } else if (dt.items && dt.items.length > 0) {
            for (const item of Array.from(dt.items)) {
                if (item && item.kind === 'file') {
                    const f = item.getAsFile && item.getAsFile();
                    if (f) {
                        out.push({
                            name: f.name || (f.type && f.type.startsWith('image/') ? 'pasted-image.png' : 'pasted-file'),
                            size: typeof f.size === 'number' ? f.size : 0,
                            type: typeof f.type === 'string' ? f.type : '',
                        });
                    }
                }
            }
        }
        if (out.length > 0) {
            ev.preventDefault();
            onFiles(JSON.stringify(out));
        }
    };
    window.addEventListener('paste', handler, false);
    return handler;
}

export function createAntdFileObjectUrl(file) {
    if (!file || typeof URL === 'undefined' || !URL.createObjectURL) return '';
    try {
        return URL.createObjectURL(file) || '';
    } catch {
        return '';
    }
}

export function revokeAntdObjectUrl(url) {
    if (!url || typeof URL === 'undefined' || !URL.revokeObjectURL) return;
    try {
        URL.revokeObjectURL(url);
    } catch {}
}
")]
extern "C" {
    #[wasm_bindgen(js_name = installAntdWindowDropGuard)]
    fn js_install_drop_guard();
    #[wasm_bindgen(js_name = openAntdFolderPicker)]
    fn js_open_folder_picker(title: &str, on_done: &wasm_bindgen::JsValue);
    #[wasm_bindgen(js_name = installAntdWindowPasteFiles)]
    fn js_install_window_paste(on_files: &wasm_bindgen::JsValue) -> wasm_bindgen::JsValue;
    #[wasm_bindgen(js_name = createAntdFileObjectUrl)]
    fn js_create_file_object_url(file: &wasm_bindgen::JsValue) -> String;
    #[wasm_bindgen(js_name = revokeAntdObjectUrl)]
    fn js_revoke_object_url(url: &str);
}

type PendingFolderDone = (Box<dyn FnOnce(HostState<'_>, Option<PathBuf>, &mut Tx)>, Option<PathBuf>);

const MAX_CACHED_WEB_FILES: usize = 16;

#[derive(Default)]
struct WebHostInner {
    waker: Option<Waker>,
    image_cache: Option<rune::ImageCache>,
    route_epoch: u64,
    file_meta: HashMap<String, (u64, Option<String>)>,
    file_handles: HashMap<String, FileHandle>,
    file_order: VecDeque<String>,
    blob_urls: HashMap<String, String>,
    folder_entries: HashMap<String, Vec<PathBuf>>,
    pending_folders: VecDeque<PendingFolderDone>,
    pending_paste_files: VecDeque<Vec<PathBuf>>,
    paste_observers: Vec<Rc<dyn Fn(HostState<'_>, ClipboardData, &mut Tx)>>,
    active_folder_cb: Option<Closure<dyn FnMut(String)>>,
    paste_cb: Option<Closure<dyn FnMut(String)>>,
    paste_installed: bool,
}

impl Drop for WebHostInner {
    fn drop(&mut self) {
        for (_, url) in self.blob_urls.drain() {
            js_revoke_object_url(&url);
        }
    }
}

/// Browser [`DesktopHost`] wiring real HTML5 drag-and-drop, `<input type="file">`,
/// `<input type="file" webkitdirectory>`, and clipboard file paste into `antd-gallery`.
pub struct WebGalleryHost {
    inner: Rc<RefCell<WebHostInner>>,
}

impl Default for WebGalleryHost {
    fn default() -> Self {
        Self::new()
    }
}

impl WebGalleryHost {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(WebHostInner::default())),
        }
    }

    pub fn set_waker(&self, waker: Waker) {
        js_install_drop_guard();
        let inner_rc = Rc::clone(&self.inner);
        let install_paste = {
            let mut inner = self.inner.borrow_mut();
            inner.waker = Some(waker.clone());
            inner.image_cache = Some(rune::ImageCache::new(waker.clone()));
            let should = !inner.paste_installed;
            inner.paste_installed = true;
            should
        };
        if install_paste {
            let cb = Closure::<dyn FnMut(String)>::new(move |json: String| {
                let paths = record_json_files(&inner_rc, &json);
                if paths.is_empty() {
                    return;
                }
                let wake = {
                    let mut st = inner_rc.borrow_mut();
                    st.pending_paste_files.push_back(paths);
                    st.waker.clone()
                };
                if let Some(w) = wake {
                    w();
                }
            });
            let _ = js_install_window_paste(cb.as_ref());
            self.inner.borrow_mut().paste_cb = Some(cb);
        }
    }

    /// Clears pending async drops/pastes/folder picks and invalidates in-flight callbacks when
    /// navigating between gallery routes so stale file events never fire into an unmounted page.
    pub fn reset_for_route_change(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.route_epoch = inner.route_epoch.wrapping_add(1);
        inner.paste_observers.clear();
        inner.pending_paste_files.clear();
        inner.pending_folders.clear();
        inner.active_folder_cb = None;
    }

    /// Drains asynchronous folder-picker and window-paste results inside `AppSpec::poll`.
    pub fn drain_pending(&self, state: &mut GalleryState, tx: &mut Tx) -> bool {
        let (folders, pastes, observers) = {
            let mut inner = self.inner.borrow_mut();
            let folders: Vec<_> = inner.pending_folders.drain(..).collect();
            let pastes: Vec<_> = inner.pending_paste_files.drain(..).collect();
            let observers = if pastes.is_empty() {
                Vec::new()
            } else {
                inner.paste_observers.clone()
            };
            (folders, pastes, observers)
        };
        let mut changed = false;
        for (cb, opt_dir) in folders {
            cb(HostState::Any(state), opt_dir, tx);
            changed = true;
        }
        for files in pastes {
            let data = ClipboardData {
                text: None,
                files,
                image_png: None,
            };
            for obs in &observers {
                obs(HostState::Any(state), data.clone(), tx);
            }
            changed = true;
        }
        changed
    }

    fn with_cache<R>(&self, f: impl FnOnce(&rune::ImageCache) -> R) -> R {
        let mut inner = self.inner.borrow_mut();
        let wake = inner.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {}));
        let cache = inner.image_cache.get_or_insert_with(|| rune::ImageCache::new(wake));
        f(cache)
    }
}

fn record_file_handles(inner_rc: &Rc<RefCell<WebHostInner>>, handles: &[FileHandle]) -> Vec<PathBuf> {
    let mut inner = inner_rc.borrow_mut();
    let mut out = Vec::with_capacity(handles.len());
    for h in handles {
        let name = h.name().to_owned();
        if name.is_empty() {
            continue;
        }
        if let Some(sz) = h.size() {
            let mime = h.mime().map(str::to_owned);
            inner.file_meta.insert(name.clone(), (sz, mime));
        }
        if let Some(old_url) = inner.blob_urls.remove(&name) {
            js_revoke_object_url(&old_url);
        }
        inner.file_handles.insert(name.clone(), h.clone());
        inner.file_order.retain(|k| k != &name);
        inner.file_order.push_back(name.clone());
        while inner.file_order.len() > MAX_CACHED_WEB_FILES {
            if let Some(evicted) = inner.file_order.pop_front() {
                inner.file_handles.remove(&evicted);
                if let Some(old_url) = inner.blob_urls.remove(&evicted) {
                    js_revoke_object_url(&old_url);
                }
            }
        }
        out.push(PathBuf::from(name));
    }
    out
}

fn record_json_files(inner_rc: &Rc<RefCell<WebHostInner>>, json: &str) -> Vec<PathBuf> {
    if json.trim().is_empty() {
        return Vec::new();
    }
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut inner = inner_rc.borrow_mut();
    let mut paths = Vec::with_capacity(items.len());
    for item in items {
        let Some(name) = item.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let mime = item
            .get("type")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        inner.file_meta.insert(name.to_owned(), (size, mime));
        paths.push(PathBuf::from(name));
    }
    paths
}

fn to_rune_dialog_options(options: &FileDialogOptions) -> RuneFileDialogOptions {
    let mut ropts = RuneFileDialogOptions {
        title: options.title.clone().unwrap_or_default(),
        directory: options.default_directory.clone(),
        file_name: options.file_name.clone(),
        ..Default::default()
    };
    for f in &options.filters {
        let exts: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
        ropts = ropts.filter(&f.name, &exts);
    }
    ropts
}

fn clipboard_data_from_content(content: &rune::ClipboardContent) -> ClipboardData {
    let text = {
        let trimmed = content.text().trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    };
    ClipboardData {
        text,
        files: content.files().to_vec(),
        image_png: content.image().map(|img| img.png().to_vec()),
    }
}

impl FileDialogProvider for WebGalleryHost {
    fn pick_files(&self, _options: &FileDialogOptions) -> Vec<PathBuf> {
        Vec::new()
    }

    fn pick_folder(&self, _options: &FileDialogOptions) -> Option<PathBuf> {
        None
    }

    fn request_files(
        &self,
        _state: HostState<'_>,
        options: &FileDialogOptions,
        tx: &mut Tx,
        on_result: Box<dyn FnOnce(HostState<'_>, Vec<PathBuf>, &mut Tx)>,
    ) {
        let ropts = to_rune_dialog_options(options);
        let inner_rc = Rc::clone(&self.inner);
        if options.multiple {
            tx.pick_files_erased(ropts, move |sa, res, tx| {
                if let Ok(Some(handles)) = res {
                    let paths = record_file_handles(&inner_rc, &handles);
                    on_result(HostState::Access(sa), paths, tx);
                }
            });
        } else {
            tx.pick_file_erased(ropts, move |sa, res, tx| {
                if let Ok(Some(handle)) = res {
                    let paths = record_file_handles(&inner_rc, &[handle]);
                    on_result(HostState::Access(sa), paths, tx);
                }
            });
        }
    }

    fn request_folder(
        &self,
        _state: HostState<'_>,
        options: &FileDialogOptions,
        _tx: &mut Tx,
        on_result: Box<dyn FnOnce(HostState<'_>, Option<PathBuf>, &mut Tx)>,
    ) {
        let title = options.title.as_deref().unwrap_or("Choose folder");
        let inner_rc = Rc::clone(&self.inner);
        let start_epoch = inner_rc.borrow().route_epoch;
        let slot_cb = Rc::new(RefCell::new(Some(on_result)));
        let cb = Closure::<dyn FnMut(String)>::new(move |json: String| {
            if inner_rc.borrow().route_epoch != start_epoch {
                let _ = slot_cb.borrow_mut().take();
                return;
            }
            let paths = record_json_files(&inner_rc, &json);
            let chosen_dir = if let Some(first) = paths.first() {
                let first_str = first.to_string_lossy().replace('\\', "/");
                let root_name = first_str
                    .split('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("folder")
                    .to_owned();
                inner_rc
                    .borrow_mut()
                    .folder_entries
                    .insert(root_name.clone(), paths);
                Some(PathBuf::from(root_name))
            } else {
                None
            };
            let wake = if let Some(user_cb) = slot_cb.borrow_mut().take() {
                let mut inner = inner_rc.borrow_mut();
                if inner.route_epoch != start_epoch {
                    return;
                }
                inner.active_folder_cb = None;
                inner.pending_folders.push_back((user_cb, chosen_dir));
                inner.waker.clone()
            } else {
                None
            };
            if let Some(w) = wake {
                w();
            }
        });
        let js_fn = cb.as_ref().clone();
        self.inner.borrow_mut().active_folder_cb = Some(cb);
        js_open_folder_picker(title, &js_fn);
    }

    fn attach_file_drop(&self, mut el: El, hooks: FileDropHooks) -> El {
        if !hooks.accept_extensions.is_empty() {
            let exts: Vec<&str> = hooks.accept_extensions.iter().map(String::as_str).collect();
            el = el.accepts_extensions(&exts);
        }
        let inner_drop = Rc::clone(&self.inner);
        let on_drop = hooks.on_drop;
        el = el.on_drop_file_handles::<GalleryState>(move |s, handles, tx| {
            let paths = record_file_handles(&inner_drop, handles);
            on_drop(HostState::Any(s), &paths, tx);
        });
        if let Some(rej) = hooks.on_rejected {
            let inner_rej = Rc::clone(&self.inner);
            el = el.on_drop_rejected_file_handles::<GalleryState>(move |s, handles, tx| {
                let paths = record_file_handles(&inner_rej, handles);
                rej(HostState::Any(s), &paths, tx);
            });
        }
        if let Some(hov) = hooks.on_hover {
            el = el.on_drop_hover_handler(rune::BoolHandler::from_erased(move |sa, over, tx| {
                hov(HostState::Access(sa), over, tx);
            }));
        }
        if let Some(rhov) = hooks.on_rejected_hover {
            el = el.on_drop_rejected_hover_handler(rune::BoolHandler::from_erased(
                move |sa, over, tx| rhov(HostState::Access(sa), over, tx),
            ));
        }
        el
    }

    fn load_image_bytes(&self, bytes: &[u8]) -> Option<Pixels> {
        if bytes.is_empty() {
            return None;
        }
        let img = self.with_cache(|c| c.load(bytes.to_vec()));
        Some(img.pixels().clone())
    }

    fn file_metadata(&self, path: &Path) -> Option<(u64, Option<String>)> {
        let norm = path.to_string_lossy().replace('\\', "/");
        let inner = self.inner.borrow();
        inner.file_meta.get(&norm).cloned().or_else(|| {
            path.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| inner.file_meta.get(n).cloned())
        })
    }

    fn list_folder_entries(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        let norm = folder.to_string_lossy().replace('\\', "/");
        self.inner.borrow().folder_entries.get(&norm).cloned()
    }

    fn resolve_file_url(&self, path: &Path) -> Option<String> {
        let norm = path.to_string_lossy().replace('\\', "/");
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        let mut inner = self.inner.borrow_mut();
        if let Some(url) = inner.blob_urls.get(&norm) {
            return Some(url.clone());
        }
        if let Some(ref base) = basename
            && let Some(url) = inner.blob_urls.get(base)
        {
            return Some(url.clone());
        }
        let (key, handle) = if let Some(h) = inner.file_handles.get(&norm) {
            (norm, h.clone())
        } else if let Some(base) = basename
            && let Some(h) = inner.file_handles.get(&base)
        {
            (base, h.clone())
        } else {
            return None;
        };
        let js_file = handle.js_file()?;
        let url = js_create_file_object_url(&js_file);
        if url.is_empty() {
            return None;
        }
        inner.blob_urls.insert(key, url.clone());
        Some(url)
    }
}

impl ClipboardProvider for WebGalleryHost {
    fn read_clipboard_text(&self) -> Option<String> {
        None
    }

    fn write_clipboard_text(&self, _text: &str) -> bool {
        false
    }

    fn request_write_clipboard(&self, text: &str, tx: &mut Tx) -> bool {
        tx.copy(text.to_owned());
        true
    }

    fn attach_root_paste(
        &self,
        el: El,
        on_paste: Rc<dyn Fn(HostState<'_>, ClipboardData, &mut Tx)>,
    ) -> El {
        self.inner.borrow_mut().paste_observers = vec![Rc::clone(&on_paste)];
        el.on_paste_content::<GalleryState>(move |s, content, tx| {
            let data = clipboard_data_from_content(content);
            on_paste(HostState::Any(s), data, tx);
        })
    }

    fn clear_root_paste(&self) {
        self.inner.borrow_mut().paste_observers.clear();
    }
}

impl WindowControlProvider for WebGalleryHost {
    fn window_action(&self, _action: WindowAction) {}
}
