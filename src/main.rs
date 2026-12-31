mod backend;
mod config;
mod grabs;
mod layout;
mod state;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(env_filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        tracing_subscriber::fmt().with_env_filter(env_filter).init();
    } else {
        tracing_subscriber::fmt().init();
    }

    let args: Vec<String> = std::env::args().collect();
    let force_tty = args.iter().any(|a| a == "--tty");
    let force_winit = args.iter().any(|a| a == "--winit");

    let has_host_display =
        std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some();

    if !force_tty && (force_winit || has_host_display) {
        #[cfg(feature = "winit")]
        {
            tracing::info!("Starting owm with winit (nested) backend");
            return backend::winit::run();
        }
        #[cfg(not(feature = "winit"))]
        {
            return Err("Built without `winit` feature; run on a TTY or rebuild with `--features winit`".into());
        }
    }

    #[cfg(feature = "tty")]
    {
        tracing::info!("Starting owm with TTY (DRM/udev/libinput) backend");
        backend::tty::run()
    }
    #[cfg(not(feature = "tty"))]
    {
        Err("Built without `tty` feature; rebuild with `--features tty`".into())
    }
}
