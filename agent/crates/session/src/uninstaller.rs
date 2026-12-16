//! Authenticated Uninstallation Workflow for FamShield Session Helper.
//!
//! Provides a secure, PIN-protected uninstallation interface.
//! Prevents unauthorized uninstallation by children while allowing parents
//! to cleanly remove FamShield and restore network DNS settings to default.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracing::{error, info, warn};

#[cfg(windows)]
use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetDesktopWindow,
            GetDlgItem, GetMessageW, GetWindowRect, GetWindowTextW, MessageBoxW, PostQuitMessage,
            RegisterClassW, SetForegroundWindow, ShowWindow, TranslateMessage, BS_DEFPUSHBUTTON,
            ES_CENTER, ES_PASSWORD, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, SW_SHOW, WM_CLOSE,
            WM_COMMAND, WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED,
            WS_SYSMENU, WS_VISIBLE,
        },
    },
};

static UNINSTALL_DIALOG_ACTIVE: AtomicBool = AtomicBool::new(false);
static RECOVERY_UNLOCKED: AtomicBool = AtomicBool::new(false);

const ID_EDIT_PIN: usize = 201;
const ID_BTN_OK: usize = 202;
const ID_BTN_CANCEL: usize = 203;
const ID_EDIT_OTP: usize = 204;
const ID_BTN_FORGOT: usize = 205;
const ID_REC_CHALLENGE: usize = 301;
const ID_REC_RESPONSE: usize = 302;
const ID_REC_BTN_OK: usize = 303;
const ID_REC_BTN_CANCEL: usize = 304;

#[derive(Debug)]
enum UninstallOutcome {
    Success,
    WrongPin,
    RequiresOtp,
    InvalidOtp,
    Locked,
}

pub struct Uninstaller;

impl Uninstaller {
    /// Launches the Master PIN prompt dialog to authenticate uninstallation
    pub fn prompt_and_uninstall() {
        #[cfg(windows)]
        {
            if UNINSTALL_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
                return;
            }

            let handle = std::thread::spawn(|| {
                unsafe {
                    Self::run_uninstall_dialog();
                }
                UNINSTALL_DIALOG_ACTIVE.store(false, Ordering::SeqCst);
            });

            let _ = handle.join();
        }
    }

    #[cfg(windows)]
    unsafe fn run_uninstall_dialog() {
        let instance = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => return,
        };

        let class_name = w!("FamShieldUninstallDialogClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(Self::wndproc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(16 as *mut core::ffi::c_void),
            ..Default::default()
        };

        let _ = RegisterClassW(&wc);

        let dlg_width = 440;
        let dlg_height = 250;

        let hwnd_desktop = GetDesktopWindow();
        let mut desk_rect = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd_desktop, &mut desk_rect);

        let pos_x = (desk_rect.right - dlg_width) / 2;
        let pos_y = (desk_rect.bottom - dlg_height) / 2;

        let hwnd = match CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            class_name,
            w!("FamShield - Xác Thực Gỡ Cài Đặt"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            pos_x,
            pos_y,
            dlg_width,
            dlg_height,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };

        // Static prompt description
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Vui lòng nhập Master PIN (hoặc chỉ nhập Mã 2FA OTP nếu đã bật 2FA).\nSau khi gỡ, toàn bộ cấu hình mạng DNS sẽ được khôi phục."),
            WS_CHILD | WS_VISIBLE,
            24,
            14,
            380,
            36,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        // Label for PIN
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Mã Master PIN:"),
            WS_CHILD | WS_VISIBLE,
            24,
            62,
            140,
            20,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        // Edit box for PIN
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    (ES_CENTER | ES_PASSWORD) as u32,
                ),
            170,
            59,
            220,
            26,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_EDIT_PIN as _,
            )),
            Some(instance.into()),
            None,
        );

        // Label for OTP
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Mã 2FA OTP (nếu có):"),
            WS_CHILD | WS_VISIBLE,
            24,
            98,
            140,
            20,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        // Edit box for OTP
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_CENTER as u32),
            170,
            95,
            220,
            26,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_EDIT_OTP as _,
            )),
            Some(instance.into()),
            None,
        );

        // Button OK
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Gỡ Cài Đặt"),
            WS_CHILD
                | WS_VISIBLE
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            24,
            145,
            115,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_BTN_OK as _,
            )),
            Some(instance.into()),
            None,
        );

        // Button Forgot PIN / Recovery Unlock
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Quên PIN / Mở Khóa"),
            WS_CHILD | WS_VISIBLE,
            150,
            145,
            140,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_BTN_FORGOT as _,
            )),
            Some(instance.into()),
            None,
        );

        // Button Cancel
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Hủy"),
            WS_CHILD | WS_VISIBLE,
            300,
            145,
            90,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_BTN_CANCEL as _,
            )),
            Some(instance.into()),
            None,
        );

        let _ = SetForegroundWindow(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    #[cfg(windows)]
    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let cmd_id = wparam.0 & 0xffff;
                if cmd_id == ID_BTN_OK {
                    let mut pin_buf = [0u16; 64];
                    let edit_pin_hwnd =
                        GetDlgItem(Some(hwnd), ID_EDIT_PIN as i32).unwrap_or_default();
                    let pin_len = GetWindowTextW(edit_pin_hwnd, &mut pin_buf);

                    let mut otp_buf = [0u16; 64];
                    let edit_otp_hwnd =
                        GetDlgItem(Some(hwnd), ID_EDIT_OTP as i32).unwrap_or_default();
                    let otp_len = GetWindowTextW(edit_otp_hwnd, &mut otp_buf);

                    if pin_len > 0 || otp_len > 0 {
                        let entered_pin = if pin_len > 0 {
                            let s = String::from_utf16_lossy(&pin_buf[..pin_len as usize]);
                            let trimmed = s.trim().to_string();
                            if trimmed.is_empty() {
                                None
                            } else {
                                Some(trimmed)
                            }
                        } else {
                            None
                        };
                        let entered_otp = if otp_len > 0 {
                            let s = String::from_utf16_lossy(&otp_buf[..otp_len as usize]);
                            let trimmed = s.trim().to_string();
                            if trimmed.is_empty() {
                                None
                            } else {
                                Some(trimmed)
                            }
                        } else {
                            None
                        };

                        let port = famshield_service::get_active_admin_port();

                        match Self::send_uninstall_request(
                            port,
                            entered_pin.as_deref(),
                            entered_otp.as_deref(),
                        )
                        .or_else(|service_err| {
                            warn!(
                                "FamShield service unreachable on port {} ({}). Falling back to offline Master PIN/2FA verification...",
                                port, service_err
                            );
                            Self::verify_offline_and_uninstall(
                                entered_pin.as_deref(),
                                entered_otp.as_deref(),
                            )
                        }) {
                            Ok(UninstallOutcome::Success) => {
                                info!("Uninstall request authenticated successfully.");
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Xác thực Master PIN thành công!\n\nFamShield đang tiến hành khôi phục cấu hình mạng DNS về ban đầu và dọn dẹp hệ thống..."),
                                    w!("FamShield - Đang Gỡ Cài Đặt"),
                                    MB_ICONINFORMATION | MB_OK,
                                );
                                let _ = DestroyWindow(hwnd);
                            }
                            Ok(UninstallOutcome::RequiresOtp) => {
                                warn!("Master PIN ok, but 2FA OTP is required.");
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Tài khoản đang kích hoạt xác thực 2 lớp (2FA).\n\nVui lòng nhập thêm mã OTP 6 số từ ứng dụng Authenticator hoặc mã dự phòng vào ô 'Mã 2FA OTP' để xác nhận."),
                                    w!("Yêu Cầu Xác Thực 2FA"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                            Ok(UninstallOutcome::InvalidOtp) => {
                                warn!("2FA OTP or backup code invalid.");
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Mã OTP 2FA hoặc mã dự phòng không chính xác!\nVui lòng kiểm tra lại."),
                                    w!("Xác Thực 2FA Thất Bại"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                            Ok(UninstallOutcome::Locked) => {
                                warn!("Master PIN account locked due to failed attempts.");
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Tài khoản tạm thời bị khóa do nhập sai nhiều lần.\nVui lòng đợi hết thời gian khóa trước khi thử lại."),
                                    w!("Tài Khoản Tạm Khóa"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                            Ok(UninstallOutcome::WrongPin) => {
                                warn!("Master PIN verification failed for uninstall.");
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Mật khẩu Master PIN không chính xác!\nKhông thể thực hiện gỡ cài đặt FamShield."),
                                    w!("Xác Thực Thất Bại"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                            Err(e) => {
                                error!("Failed to send uninstallation request: {}", e);
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Không thể gửi yêu cầu gỡ cài đặt đến FamShield Service.\nVui lòng đảm bảo dịch vụ đang chạy."),
                                    w!("Lỗi Kết Nối"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                        }
                    } else {
                        MessageBoxW(
                            Some(hwnd),
                            w!("Vui lòng nhập Master PIN hoặc Mã 2FA OTP."),
                            w!("Cảnh báo"),
                            MB_ICONWARNING | MB_OK,
                        );
                    }
                } else if cmd_id == ID_BTN_FORGOT {
                    let _ = ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
                    let unlocked = Self::run_recovery_uninstall_dialog();
                    if unlocked {
                        let _ = DestroyWindow(hwnd);
                    } else {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = SetForegroundWindow(hwnd);
                    }
                } else if cmd_id == ID_BTN_CANCEL {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn send_uninstall_request(
        port: u16,
        pin: Option<&str>,
        otp: Option<&str>,
    ) -> Result<UninstallOutcome, String> {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
            .map_err(|e| format!("Không thể kết nối đến cổng {}: {}", port, e))?;
        stream.set_read_timeout(Some(Duration::from_secs(6))).ok();
        stream.set_write_timeout(Some(Duration::from_secs(6))).ok();

        let body = serde_json::json!({
            "master_pin": pin,
            "otp_code": otp,
        })
        .to_string();

        let req = format!(
            "POST /api/system/uninstall HTTP/1.1\r\n\
             Host: 127.0.0.1:{}\r\n\
             Content-Type: application/json\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\
             \r\n\
             {}",
            port,
            body.len(),
            body
        );

        stream
            .write_all(req.as_bytes())
            .map_err(|e| e.to_string())?;

        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);

        if response.contains("\"success\":true") {
            Ok(UninstallOutcome::Success)
        } else if response.contains("\"requires_otp\":true") {
            Ok(UninstallOutcome::RequiresOtp)
        } else if response.contains("\"invalid_otp\":true") {
            Ok(UninstallOutcome::InvalidOtp)
        } else if response.contains("\"locked\":true") || response.contains("429 Too Many Requests")
        {
            Ok(UninstallOutcome::Locked)
        } else if response.contains("403 Forbidden") || response.contains("\"success\":false") {
            Ok(UninstallOutcome::WrongPin)
        } else {
            Err("Phản hồi không xác định từ dịch vụ".to_string())
        }
    }

    /// Fallback verification against local DPAPI-protected SQLite database when FamShieldService is stopped.
    fn verify_offline_and_uninstall(
        pin: Option<&str>,
        otp: Option<&str>,
    ) -> Result<UninstallOutcome, String> {
        let db_path = famshield_service::get_data_dir().join("famshield.db");
        let storage = famshield_storage::StorageEngine::open(&db_path)
            .map_err(|e| format!("Không thể mở cơ sở dữ liệu cục bộ: {}", e))?;

        let verify_totp_code = |code: &str| -> bool {
            if let Ok(Some(cfg)) = storage.get_parent_totp_config() {
                if !cfg.enabled {
                    return false;
                }
                if code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(unprotected) =
                        famshield_local_admin::unprotect_machine_secret(&cfg.encrypted_secret)
                    {
                        let computer_name = famshield_windows::get_computer_name();
                        let account_name = format!("Parent ({})", computer_name);
                        if let Ok(true) = famshield_local_admin::totp::TotpManager::verify_code(
                            &unprotected.plaintext,
                            &account_name,
                            code,
                        ) {
                            return true;
                        }
                    }
                }
                let hash = famshield_local_admin::totp::TotpManager::hash_backup_code(code);
                if let Ok(true) = storage.verify_and_consume_backup_code(&hash) {
                    return true;
                }
            }
            false
        };

        let pin_str = pin.map(str::trim).filter(|s| !s.is_empty());
        let otp_str = otp.map(str::trim).filter(|s| !s.is_empty());

        if let Some(pin_val) = pin_str {
            match famshield_local_admin::MasterPinAuthenticator::verify_storage_pin(
                &storage, pin_val,
            ) {
                Ok(true) => {}
                Ok(false) => return Ok(UninstallOutcome::WrongPin),
                Err(famshield_local_admin::AuthError::Locked(_)) => {
                    return Ok(UninstallOutcome::Locked)
                }
                Err(famshield_local_admin::AuthError::NotConfigured) => {
                    warn!("Master PIN chưa được cấu hình; cho phép gỡ cài đặt ngoại tuyến.");
                }
                Err(e) => {
                    return Err(format!("Không thể xác thực Master PIN ngoại tuyến: {}", e));
                }
            }

            if let Ok(Some(cfg)) = storage.get_parent_totp_config() {
                if cfg.enabled {
                    let Some(code) = otp_str else {
                        return Ok(UninstallOutcome::RequiresOtp);
                    };
                    if !verify_totp_code(code) {
                        return Ok(UninstallOutcome::InvalidOtp);
                    }
                }
            }
        } else if let Some(code) = otp_str {
            // Allow 2FA-only uninstall when 2FA is enabled and Master PIN is omitted
            if let Ok(Some(cfg)) = storage.get_parent_totp_config() {
                if cfg.enabled {
                    if !verify_totp_code(code) {
                        return Ok(UninstallOutcome::InvalidOtp);
                    }
                } else {
                    return Ok(UninstallOutcome::WrongPin);
                }
            } else {
                return Ok(UninstallOutcome::WrongPin);
            }
        } else {
            return Ok(UninstallOutcome::WrongPin);
        }

        Self::perform_offline_teardown();
        Ok(UninstallOutcome::Success)
    }

    fn perform_offline_teardown() {
        let _ = famshield_windows::NrptManager::remove_nrpt_rule();

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;

            let _ = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "Get-NetAdapter | ForEach-Object { Set-DnsClientServerAddress -InterfaceIndex $_.InterfaceIndex -ResetServerAddresses -ErrorAction SilentlyContinue }; ipconfig /flushdns",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(dir) = exe_path.parent() {
                let unins = dir.join("unins000.exe");
                if unins.exists() {
                    let spawned = std::process::Command::new(&unins)
                        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                        .spawn();
                    #[cfg(windows)]
                    if let Err(e) = spawned {
                        // ERROR_ELEVATION_REQUIRED (740): elevate via UAC when launched from non-admin Tray
                        if e.raw_os_error() == Some(740) {
                            use windows::core::{w, PCWSTR};
                            use windows::Win32::UI::Shell::ShellExecuteW;
                            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

                            let file_w: Vec<u16> = unins
                                .to_string_lossy()
                                .encode_utf16()
                                .chain(std::iter::once(0))
                                .collect();
                            let params_w: Vec<u16> = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART"
                                .encode_utf16()
                                .chain(std::iter::once(0))
                                .collect();
                            unsafe {
                                let _ = ShellExecuteW(
                                    None,
                                    w!("runas"),
                                    PCWSTR::from_raw(file_w.as_ptr()),
                                    PCWSTR::from_raw(params_w.as_ptr()),
                                    PCWSTR::null(),
                                    SW_SHOWNORMAL,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    fn fetch_or_create_challenge() -> Result<(String, String), String> {
        let db_path = famshield_service::get_data_dir().join("famshield.db");
        let storage = famshield_storage::StorageEngine::open(&db_path)
            .map_err(|e| format!("Không thể mở cơ sở dữ liệu cục bộ: {}", e))?;
        let info = famshield_local_admin::MasterPinAuthenticator::get_or_create_recovery_challenge(
            &storage, false,
        )
        .map_err(|e| format!("Không thể tạo Khóa 1: {}", e))?;
        Ok((info.challenge_code, info.support_email))
    }

    fn send_recovery_uninstall_request(port: u16, response_code: &str) -> Result<bool, String> {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
            .map_err(|e| format!("Không thể kết nối cổng {}: {}", port, e))?;
        stream.set_read_timeout(Some(Duration::from_secs(6))).ok();
        stream.set_write_timeout(Some(Duration::from_secs(6))).ok();

        let escaped = response_code.replace('\\', "\\\\").replace('"', "\\\"");
        let body = format!(r#"{{"recovery_response":"{}"}}"#, escaped);
        let req = format!(
            "POST /api/system/uninstall HTTP/1.1\r\n\
             Host: 127.0.0.1:{}\r\n\
             Content-Type: application/json\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\
             \r\n\
             {}",
            port,
            body.len(),
            body
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| e.to_string())?;
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        Ok(resp.contains("\"success\":true"))
    }

    fn verify_recovery_offline_and_uninstall(response_code: &str) -> Result<bool, String> {
        let db_path = famshield_service::get_data_dir().join("famshield.db");
        let storage = famshield_storage::StorageEngine::open(&db_path)
            .map_err(|e| format!("Không thể mở cơ sở dữ liệu cục bộ: {}", e))?;
        let valid = famshield_local_admin::MasterPinAuthenticator::verify_recovery_response(
            &storage,
            response_code,
        )
        .map_err(|e| format!("Lỗi xác thực Khóa 2: {}", e))?;
        if valid {
            Self::perform_offline_teardown();
        }
        Ok(valid)
    }

    #[cfg(windows)]
    unsafe fn run_recovery_uninstall_dialog() -> bool {
        let (challenge_code, support_email) = match Self::fetch_or_create_challenge() {
            Ok(v) => v,
            Err(e) => {
                let wide_err: Vec<u16> = e.encode_utf16().chain(std::iter::once(0)).collect();
                MessageBoxW(
                    None,
                    windows::core::PCWSTR::from_raw(wide_err.as_ptr()),
                    w!("Lỗi Tạo Khóa Mở Khóa"),
                    MB_ICONWARNING | MB_OK,
                );
                return false;
            }
        };

        let instance = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let class_name = w!("FamShieldRecoveryUninstallClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(Self::recovery_wndproc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(16 as *mut core::ffi::c_void),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let dlg_width = 470;
        let dlg_height = 265;
        let hwnd_desktop = GetDesktopWindow();
        let mut desk_rect = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd_desktop, &mut desk_rect);

        let hwnd = match CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            class_name,
            w!("FamShield - Mở Khóa Gỡ Cài Đặt (Khóa 1 -> Khóa 2)"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            (desk_rect.right - dlg_width) / 2,
            (desk_rect.bottom - dlg_height) / 2,
            dlg_width,
            dlg_height,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(_) => return false,
        };

        let info_text = format!(
            "Gửi Khóa 1 cho Admin hoặc email hỗ trợ {} để nhận Khóa 2\n(Khóa 1 không giới hạn thời gian):",
            support_email
        );
        let wide_info: Vec<u16> = info_text.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            windows::core::PCWSTR::from_raw(wide_info.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            20,
            14,
            420,
            36,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Khóa 1 (Challenge):"),
            WS_CHILD | WS_VISIBLE,
            20,
            64,
            135,
            20,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        let wide_chal: Vec<u16> = challenge_code
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            windows::core::PCWSTR::from_raw(wide_chal.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    (ES_CENTER | 0x0800) as u32, // ES_READONLY = 0x0800
                ),
            165,
            61,
            275,
            26,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_REC_CHALLENGE as _,
            )),
            Some(instance.into()),
            None,
        );

        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Khóa 2 (từ Admin):"),
            WS_CHILD | WS_VISIBLE,
            20,
            102,
            135,
            20,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );

        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_CENTER as u32),
            165,
            99,
            275,
            26,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_REC_RESPONSE as _,
            )),
            Some(instance.into()),
            None,
        );

        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Gỡ Bằng Khóa 2"),
            WS_CHILD
                | WS_VISIBLE
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            95,
            155,
            140,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_REC_BTN_OK as _,
            )),
            Some(instance.into()),
            None,
        );

        let _ = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Đóng"),
            WS_CHILD | WS_VISIBLE,
            250,
            155,
            115,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                ID_REC_BTN_CANCEL as _,
            )),
            Some(instance.into()),
            None,
        );

        let _ = SetForegroundWindow(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);

        RECOVERY_UNLOCKED.store(false, Ordering::SeqCst);
        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        RECOVERY_UNLOCKED.load(Ordering::SeqCst)
    }

    #[cfg(windows)]
    unsafe extern "system" fn recovery_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let cmd_id = wparam.0 & 0xffff;
                if cmd_id == ID_REC_BTN_OK {
                    let mut buf = [0u16; 64];
                    let edit_hwnd =
                        GetDlgItem(Some(hwnd), ID_REC_RESPONSE as i32).unwrap_or_default();
                    let len = GetWindowTextW(edit_hwnd, &mut buf);
                    if len > 0 {
                        let code = String::from_utf16_lossy(&buf[..len as usize]);
                        let port = famshield_service::get_active_admin_port();
                        let res = Self::send_recovery_uninstall_request(port, code.trim())
                            .or_else(|_| Self::verify_recovery_offline_and_uninstall(code.trim()));
                        match res {
                            Ok(true) => {
                                RECOVERY_UNLOCKED.store(true, Ordering::SeqCst);
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Xác thực Khóa 2 thành công!\n\nFamShield đang tiến hành khôi phục DNS và gỡ cài đặt..."),
                                    w!("FamShield - Đang Gỡ Cài Đặt"),
                                    MB_ICONINFORMATION | MB_OK,
                                );
                                let _ = DestroyWindow(hwnd);
                            }
                            Ok(false) => {
                                MessageBoxW(
                                    Some(hwnd),
                                    w!("Khóa 2 không chính xác! Vui lòng kiểm tra lại."),
                                    w!("Xác Thực Thất Bại"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                            Err(e) => {
                                let wide_err: Vec<u16> =
                                    e.encode_utf16().chain(std::iter::once(0)).collect();
                                MessageBoxW(
                                    Some(hwnd),
                                    windows::core::PCWSTR::from_raw(wide_err.as_ptr()),
                                    w!("Lỗi Xác Thực"),
                                    MB_ICONWARNING | MB_OK,
                                );
                            }
                        }
                    } else {
                        MessageBoxW(
                            Some(hwnd),
                            w!("Vui lòng nhập Khóa 2 từ Admin."),
                            w!("Cảnh báo"),
                            MB_ICONWARNING | MB_OK,
                        );
                    }
                } else if cmd_id == ID_REC_BTN_CANCEL {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
