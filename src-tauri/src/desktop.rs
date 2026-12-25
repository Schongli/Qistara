// Qistara beyond its window: one copy at a time, files and session invites opened from outside (Explorer's "Open with",
// a clicked invite), and playing on in the tray once the window is closed (Settings › General, Windows and macOS).
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use tauri::plugin::{Plugin, TauriPlugin};
use tauri::{ipc::Invoke, webview::PageLoadPayload, AppHandle, Emitter, Manager, RunEvent, State, Url, Webview, Window, WindowEvent, Wry};

#[derive(Default)]
pub struct Desktop {
  /// closing the window hides it: there's a tray icon to bring it back
  stay: AtomicBool,
  /// what was asked to be opened, until the page takes it (it may still be starting)
  opened: Mutex<Vec<String>>,
}

/// The files that exist and the session invites among a program's arguments. Anything else is ignored.
fn wanted(args: impl IntoIterator<Item = String>, cwd: &Path) -> Vec<String> {
  let one = |a: String| {
    if a.starts_with("qistara://session/") {
      return Some(a);
    }
    // Linux file managers hand files over as file:// addresses
    let path = a.strip_prefix("file://").and_then(|_| Url::parse(&a).ok()?.to_file_path().ok());
    let file = path.unwrap_or_else(|| cwd.join(&a));
    (!a.starts_with('-') && file.is_file()).then(|| file.to_string_lossy().into_owned())
  };
  args.into_iter().filter_map(one).take(1000).collect()
}

/// Something was opened with Qistara: the page plays files and shows an invite (desktop.svelte.ts).
pub fn open(app: &AppHandle, args: impl IntoIterator<Item = String>, cwd: &Path) {
  let new = wanted(args, cwd);
  if !new.is_empty() {
    app.state::<Desktop>().opened.lock().unwrap().extend(new);
    let _ = app.emit("opened", ());
  }
}

#[tauri::command]
pub fn opened(desk: State<Desktop>) -> Vec<String> {
  std::mem::take(&mut *desk.opened.lock().unwrap())
}

/// What is there of a path: itself, else the nearest folder above it (the file was moved, renamed or deleted since).
fn nearest(path: &Path) -> Option<&Path> {
  path.ancestors().find(|p| p.exists())
}

/// Shows a file in the file manager, or opens a folder. When it isn't there any more the nearest folder above it opens
/// instead: true only when it was the thing itself. Folders alone are ever opened, so a path can't start a program.
#[tauri::command(async)]
pub fn show_in_folder(path: std::path::PathBuf) -> Result<bool, String> {
  let there = nearest(&path).filter(|_| path.is_absolute()).ok_or_else(|| format!("{} isn't there any more.", path.display()))?;
  let itself = there == path;
  let mut folder = there;
  if !there.is_dir() {
    match tauri_plugin_opener::reveal_item_in_dir(there) {
      Ok(()) => return Ok(itself),
      Err(e) => log::warn!("couldn't point out {}: {e}", there.display()),
    }
    folder = there.parent().unwrap_or(there);
  }
  tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())?;
  Ok(itself)
}

#[cfg_attr(debug_assertions, allow(dead_code))] // (Linux, in a build without the single-instance check)
pub fn show(app: &AppHandle) {
  if let Some(w) = app.get_webview_window("main") {
    let _ = w.show().and_then(|_| w.unminimize()).and_then(|_| w.set_focus());
  }
}

/// The tray menu's words, in the page's language.
#[derive(serde::Deserialize)]
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub struct Labels {
  play: String,
  next: String,
  previous: String,
  show: String,
  quit: String,
}

#[cfg(any(windows, target_os = "macos"))]
const TRAY: &str = "qistara";

/// Puts the tray icon there, or takes it away (no labels): with it, closing the window leaves the music playing.
#[cfg(any(windows, target_os = "macos"))]
#[tauri::command]
pub fn tray_set(app: AppHandle, desk: State<Desktop>, labels: Option<Labels>) -> Result<(), String> {
  use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
  use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
  app.remove_tray_by_id(TRAY);
  let Some(l) = labels else {
    desk.stay.store(false, SeqCst);
    return Ok(());
  };
  let make = || -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(&app, id, text, true, None::<&str>);
    let (play, next, previous) = (item("toggle", &l.play)?, item("next", &l.next)?, item("previous", &l.previous)?);
    let (show_it, quit, line) = (item("show", &l.show)?, item("quit", &l.quit)?, PredefinedMenuItem::separator(&app)?);
    let menu = Menu::with_items(&app, &[&play, &next, &previous, &line, &show_it, &quit])?;
    let mut tray = TrayIconBuilder::with_id(TRAY).tooltip("Qistara").menu(&menu).show_menu_on_left_click(cfg!(target_os = "macos"));
    if let Some(icon) = app.default_window_icon() {
      tray = tray.icon(icon.clone());
    }
    tray
      .on_menu_event(|app, e| match e.id().as_ref() {
        "show" => show(app),
        "quit" => app.exit(0),
        // the page treats these as media keys (media.svelte.ts)
        key => {
          let _ = app.emit("media-key", key);
        }
      })
      .on_tray_icon_event(|tray, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e
          && cfg!(windows)
        {
          show(tray.app_handle());
        }
      })
      .build(&app)?;
    Ok(())
  };
  make().map_err(|e| e.to_string())?;
  // only now: a window hidden without an icon to bring it back would be lost
  desk.stay.store(true, SeqCst);
  Ok(())
}
#[cfg(not(any(windows, target_os = "macos")))]
#[tauri::command]
pub fn tray_set(labels: Option<Labels>) -> Result<(), String> {
  if labels.is_some() { Err("There's no tray icon on this system.".into()) } else { Ok(()) }
}

/// The tray icon says what plays.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(unused_variables))]
pub fn playing(app: &AppHandle, title: &str, artist: &str) {
  #[cfg(any(windows, target_os = "macos"))]
  if let Some(t) = app.tray_by_id(TRAY) {
    // Windows shows 127 characters at most
    let text: String = [title, artist].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" — ").chars().take(120).collect();
    let _ = t.set_tooltip(Some(text));
  }
}

/// The libmpv plugin, kept from ending playback when the window only hides: it closes mpv on every request to close a
/// window, so it isn't told of one that is turned down. Everything else goes through to it unchanged.
pub struct Player(pub TauriPlugin<Wry>);

impl Plugin<Wry> for Player {
  fn name(&self) -> &'static str {
    self.0.name()
  }
  fn initialize(&mut self, app: &AppHandle, config: serde_json::Value) -> Result<(), Box<dyn std::error::Error>> {
    self.0.initialize(app, config)
  }
  fn initialization_script(&self) -> Option<String> {
    self.0.initialization_script()
  }
  fn window_created(&mut self, window: Window) {
    self.0.window_created(window)
  }
  fn webview_created(&mut self, webview: Webview) {
    self.0.webview_created(webview)
  }
  fn on_navigation(&mut self, webview: &Webview, url: &Url) -> bool {
    self.0.on_navigation(webview, url)
  }
  fn on_page_load(&mut self, webview: &Webview, payload: &PageLoadPayload<'_>) {
    self.0.on_page_load(webview, payload)
  }
  fn on_event(&mut self, app: &AppHandle, event: &RunEvent) {
    if let RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } = event
      && label == "main"
      && app.state::<Desktop>().stay.load(SeqCst)
    {
      api.prevent_close();
      if let Some(w) = app.get_webview_window(label) {
        let _ = w.hide();
      }
      return;
    }
    self.0.on_event(app, event)
  }
  fn extend_api(&mut self, invoke: Invoke) -> bool {
    self.0.extend_api(invoke)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn shows_a_file_or_the_nearest_folder_that_is_left() {
    let d = tempfile::tempdir().unwrap();
    let list = d.path().join("Mix");
    std::fs::create_dir(&list).unwrap();
    let song = list.join("うっせぇわ｜Ado： “Official”？.mp3");
    std::fs::write(&song, b"").unwrap();
    assert_eq!(nearest(&song), Some(song.as_path()));
    // renamed or moved since: its folder, and when that is gone too the one above
    assert_eq!(nearest(&list.join("Ado “Official”.mp3")), Some(list.as_path()));
    std::fs::remove_dir_all(&list).unwrap();
    assert_eq!(nearest(&song), Some(d.path()));
    assert!(show_in_folder("song.mp3".into()).is_err(), "a relative path names no place");
  }

  #[test]
  fn opens_files_that_exist_and_invites_only() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("song one.flac"), b"").unwrap();
    let file = d.path().join("song one.flac").to_string_lossy().into_owned();
    let invite = "qistara://session/192.168.1.5:47800#key";
    let address = Url::from_file_path(&file).unwrap().to_string();
    let args = ["song one.flac", &address, "gone.mp3", "--flag", "-x", invite, "qistara://settings", "https://example.com/a.mp3", ""];
    assert!(address.contains("song%20one.flac"));
    assert_eq!(wanted(args.map(String::from), d.path()), [file.clone(), file, invite.to_string()]);
  }
}
