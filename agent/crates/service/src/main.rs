use famshield_service::{get_data_dir, ServiceController};
use famshield_storage::StorageEngine;
use tracing::{debug, info};

pub const SERVICE_NAME: &str = "FamShieldService";

fn handle_reset_pin(args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    if let Some(pos) = args.iter().position(|a| a == "--reset-pin") {
        if let Some(new_pin) = args.get(pos + 1) {
            println!("==> [FamShield Administrator Elevation] Resetting Master PIN...");
            let db_path = get_data_dir().join("famshield.db");
            let storage = StorageEngine::open(&db_path)?;
            match famshield_local_admin::MasterPinAuthenticator::reset_pin_elevated(
                &storage, new_pin,
            ) {
                Ok(()) => {
                    println!("[FamShield] SUCCESS: Master PIN has been successfully reset!");
                    return Ok(true);
                }
                Err(e) => {
                    eprintln!("[FamShield] ERROR: Failed to reset Master PIN: {}", e);
                    std::process::exit(1);
                }
            }
        } else {
            eprintln!(
                "[FamShield] ERROR: Missing new PIN. Usage: famshield-service.exe --reset-pin <NEW_PIN>"
            );
            std::process::exit(1);
        }
    }
    Ok(false)
}

fn handle_verify_pin(args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    if let Some(pos) = args.iter().position(|a| a == "--verify-pin") {
        let Some(pin) = args.get(pos + 1) else {
            eprintln!("[FamShield] ERROR: Missing PIN. Usage: famshield-service.exe --verify-pin <PIN> [--otp <CODE>]");
            std::process::exit(1);
        };
        let otp = args
            .iter()
            .position(|a| a == "--otp")
            .and_then(|i| args.get(i + 1))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());

        let db_path = get_data_dir().join("famshield.db");
        let storage = StorageEngine::open(&db_path)?;
        match famshield_local_admin::MasterPinAuthenticator::verify_storage_pin(&storage, pin) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!("[FamShield] ERROR: Invalid Master PIN.");
                std::process::exit(1);
            }
            Err(famshield_local_admin::AuthError::NotConfigured) => {
                println!("[FamShield] NOT_CONFIGURED");
                return Ok(true);
            }
            Err(famshield_local_admin::AuthError::Locked(until)) => {
                eprintln!(
                    "[FamShield] ERROR: Account temporarily locked until {}",
                    until
                );
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("[FamShield] ERROR: PIN verification failed: {}", e);
                std::process::exit(1);
            }
        }

        if let Ok(Some(cfg)) = storage.get_parent_totp_config() {
            if cfg.enabled {
                let Some(code) = otp else {
                    eprintln!("[FamShield] REQUIRES_OTP: 2FA is enabled. Pass --otp <CODE>.");
                    std::process::exit(2);
                };
                let mut valid = false;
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
                            valid = true;
                        }
                    }
                }
                if !valid {
                    let hash = famshield_local_admin::totp::TotpManager::hash_backup_code(code);
                    if let Ok(true) = storage.verify_and_consume_backup_code(&hash) {
                        valid = true;
                    }
                }
                if !valid {
                    eprintln!("[FamShield] ERROR: Invalid 2FA OTP or backup code.");
                    std::process::exit(1);
                }
            }
        }

        println!("[FamShield] VERIFIED");
        return Ok(true);
    }
    Ok(false)
}

#[cfg(windows)]
windows_service::define_windows_service!(ffi_service_main, my_service_main);

#[cfg(windows)]
fn my_service_main(args: Vec<std::ffi::OsString>) {
    if let Err(e) = service_main_entry(args) {
        tracing::error!("FamShield service execution failed: {:?}", e);
    }
}

#[cfg(windows)]
fn run_windows_service() -> Result<(), windows_service::Error> {
    use windows_service::service_dispatcher;
    service_dispatcher::start(SERVICE_NAME, ffi_service_main)
}

#[cfg(windows)]
fn service_main_entry(_args: Vec<std::ffi::OsString>) -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Duration;
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};

    let rt = tokio::runtime::Runtime::new()?;
    let (shutdown_tx, shutdown_rx) = tokio::sync::broadcast::channel(1);
    let shutdown_tx_clone = shutdown_tx.clone();

    let event_handler = move |control_event| -> ServiceControlHandlerResult {
        match control_event {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                info!("Windows SCM requested service stop/shutdown");
                let _ = shutdown_tx_clone.send(());
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        }
    };

    let status_handle = service_control_handler::register(SERVICE_NAME, event_handler)?;

    // Report RUNNING status to SCM
    status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Running,
        controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    })?;

    // Execute ServiceController in Tokio runtime
    rt.block_on(async {
        let db_path = get_data_dir().join("famshield.db");
        match StorageEngine::open(&db_path) {
            Ok(storage) => {
                let controller = ServiceController::new(storage);
                controller.run(shutdown_rx).await;
            }
            Err(e) => {
                tracing::error!("Failed to initialize database: {}", e);
            }
        }
    });

    // Report STOPPED status to SCM upon clean exit
    status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Stopped,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    })?;

    Ok(())
}

fn run_console() -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        info!("Starting FamShield Service in interactive console mode...");
        let db_path = get_data_dir().join("famshield.db");
        let storage = StorageEngine::open(&db_path)?;
        let controller = ServiceController::new(storage);

        let (shutdown_tx, shutdown_rx) = tokio::sync::broadcast::channel(1);
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.ok();
            info!("Ctrl+C signal received, shutting down gracefully...");
            let _ = shutdown_tx.send(());
        });

        controller.run(shutdown_rx).await;
        info!("FamShield Service console execution finished.");
        Ok(())
    })
}

fn init_logging() -> tracing_appender::non_blocking::WorkerGuard {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let log_dir = get_data_dir().join("logs");
    let _ = std::fs::create_dir_all(&log_dir);

    let file_appender = tracing_appender::rolling::daily(&log_dir, "famshield-service.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false);

    let stdout_layer = tracing_subscriber::fmt::layer().with_writer(std::io::stdout);

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stdout_layer)
        .init();

    guard
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install process-level Rustls CryptoProvider (aws-lc-rs) before any TLS/NATS/HTTP call,
    // preventing runtime panic when both `ring` and `aws-lc-rs` exist in Cargo.lock.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let _guard = init_logging();

    let args: Vec<String> = std::env::args().collect();
    if handle_reset_pin(&args)? {
        return Ok(());
    }
    if handle_verify_pin(&args)? {
        return Ok(());
    }

    let is_console = args
        .iter()
        .any(|a| a == "--console" || a == "-c" || a == "run-console");

    #[cfg(windows)]
    if !is_console {
        // Attempt starting under Windows Service Control Manager (SCM)
        if let Err(e) = run_windows_service() {
            debug!("SCM connect returned: {}. Falling back to console mode.", e);
            return run_console();
        }
        return Ok(());
    }

    run_console()
}
