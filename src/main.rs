#![windows_subsystem = "windows"]

pub mod engine;
pub mod platform;
pub mod tray;

use std::sync::Arc;

use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tray_icon::menu::MenuEvent;
use tray_icon::TrayIconEvent;

use crate::engine::{InputMethod, SharedConfig, ToneStyle};
use crate::tray::{SystemTrayController, TrayCommand};

/// Sự kiện tùy chỉnh truyền về vòng lặp UI chính trên luồng Main.
#[derive(Debug)]
enum UserAppEvent {
    TrayIcon(TrayIconEvent),
    Menu(MenuEvent),
    HookToggledState,
    QuickAddMacro(String),
}

#[cfg(windows)]
fn main() {
    if let Err(err) = run_app() {
        show_error_dialog(&err);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Ứng dụng bộ gõ Viki chỉ hỗ trợ hệ điều hành Windows 10/11.");
    std::process::exit(1);
}

#[cfg(windows)]
fn run_app() -> Result<(), String> {
    use crate::platform::macro_window::{
        show_macro_manager_window, show_macro_manager_with_shortcut,
    };
    use crate::platform::windows_hook::{capture_word_at_cursor, WindowsHookManager};

    let config = Arc::new(SharedConfig::new(true, InputMethod::Telex, ToneStyle::Old));

    let event_loop = EventLoopBuilder::<UserAppEvent>::with_user_event().build();

    let proxy_tray = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        let _ = proxy_tray.send_event(UserAppEvent::TrayIcon(event));
    }));

    let proxy_menu = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy_menu.send_event(UserAppEvent::Menu(event));
    }));

    let tray_controller = SystemTrayController::new(&config)?;

    let proxy_hook = event_loop.create_proxy();
    let notify_ui: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = proxy_hook.send_event(UserAppEvent::HookToggledState);
    });
    let notify_from_macro_ui = Arc::clone(&notify_ui);
    let proxy_quick_macro = event_loop.create_proxy();
    let on_quick_add_macro: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |word| {
        let _ = proxy_quick_macro.send_event(UserAppEvent::QuickAddMacro(word));
    });
    let mut hook_manager = Some(WindowsHookManager::start(
        Arc::clone(&config),
        notify_ui,
        on_quick_add_macro,
    )?);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UserAppEvent::TrayIcon(tray_ev)) => {
                tray_controller.handle_tray_event(tray_ev, &config);
            }
            Event::UserEvent(UserAppEvent::Menu(menu_ev)) => {
                match tray_controller.handle_menu_event(menu_ev, &config) {
                    TrayCommand::None => {}
                    TrayCommand::OpenMacroManager => {
                        show_macro_manager_window(
                            Arc::clone(&config),
                            Some(Arc::clone(&notify_from_macro_ui)),
                        );
                    }
                    TrayCommand::AutostartError(err) => {
                        show_error_dialog(&err);
                    }
                    TrayCommand::Exit => {
                        if let Some(mut manager) = hook_manager.take() {
                            manager.stop();
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(UserAppEvent::HookToggledState) => {
                tray_controller.sync_visual_state(&config);
            }
            Event::UserEvent(UserAppEvent::QuickAddMacro(word)) => {
                let captured = if word.trim().is_empty() {
                    capture_word_at_cursor()
                } else {
                    Some(word)
                };
                show_macro_manager_with_shortcut(
                    Arc::clone(&config),
                    Some(Arc::clone(&notify_from_macro_ui)),
                    captured.as_deref(),
                );
            }
            Event::LoopDestroyed => {
                if let Some(mut manager) = hook_manager.take() {
                    manager.stop();
                }
            }
            _ => {}
        }
    });
}

#[cfg(windows)]
fn show_error_dialog(message: &str) {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let title_utf16: Vec<u16> = "Viki IME - Thông báo lỗi\0".encode_utf16().collect();
    let mut msg_utf16: Vec<u16> = message.encode_utf16().collect();
    msg_utf16.push(0);

    unsafe {
        MessageBoxW(
            null_mut(),
            msg_utf16.as_ptr(),
            title_utf16.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
