use eframe::egui;
use roko_session::{GatewayHost, GatewayOperation, GatewayResponse};
mod profiling;

struct Desktop {
    editor: roko_ui::Editor,
    _recovery: roko_session::RecoveryService,
    _bridge: roko_bridge::BridgeHost,
    _owner: GatewayHost,
    confirm_close: bool,
    allow_close: bool,
    profiler: Option<profiling::Profiler>,
}

impl eframe::App for Desktop {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let started = self.profiler.as_ref().map(|_| std::time::Instant::now());
        let ctx = ui.ctx().clone();
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && self.editor.has_unsaved()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
            self.editor.cancel_stroke();
        }
        ui.add_enabled_ui(!self.confirm_close, |ui| self.editor.show(ui));
        if self.confirm_close {
            egui::Window::new("Close Roko?").collapsible(false).resizable(false).show(&ctx,|ui|{
                ui.label("There are unsaved documents or pending changes. Save them before closing if needed.");
                ui.horizontal(|ui|{
                    if ui.button("Keep editing").clicked() { self.confirm_close=false; }
                    if ui.button("Discard and close").clicked() { self.allow_close=true;ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
            });
        }
        if let (Some(profiler), Some(started)) = (&mut self.profiler, started) {
            profiler.record(started, started.elapsed(), self.editor.frame_observation());
        }
    }

    fn on_exit(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.finish();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--root")) {
        return Err(
            "usage: roko-desktop --root <existing-directory> [--profile-output <new-file>]".into(),
        );
    }
    let root = std::path::PathBuf::from(args.next().ok_or("--root requires a directory")?)
        .canonicalize()?;
    let profile_path = match args.next() {
        Some(flag) if flag == "--profile-output" => Some(std::path::PathBuf::from(
            args.next()
                .ok_or("--profile-output requires a new file path")?,
        )),
        Some(_) => return Err("unexpected argument".into()),
        None => None,
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let profiler = profile_path
        .as_deref()
        .map(profiling::Profiler::create)
        .transpose()?;
    let owner = GatewayHost::start(&root)?;
    let bridge = roko_bridge::BridgeHost::start(owner.handle(), &root)?;
    let GatewayResponse::Registered { session, client } = owner
        .handle()
        .try_send(GatewayOperation::Register)?
        .receive()?
    else {
        return Err("unexpected owner registration response".into());
    };
    let endpoint = bridge.descriptor_path().to_owned();
    println!("{}", endpoint.display());
    let recovery = roko_session::RecoveryService::start(
        owner.handle(),
        &root,
        std::time::Duration::from_secs(30),
    )?;
    let mut editor = roko_ui::Editor::new(owner.handle(), session, client, endpoint, root);
    editor.attach_recovery(recovery.handle());
    let wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    #[cfg(windows)]
    let wgpu_options = {
        let mut options = wgpu_options;
        if std::env::var_os("WGPU_BACKEND").is_none()
            && let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup
        {
            setup.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
        }
        options
    };
    let options = eframe::NativeOptions {
        wgpu_options,
        renderer: eframe::Renderer::Wgpu,
        dithering: false,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Roko",
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(Desktop {
                editor,
                _recovery: recovery,
                _bridge: bridge,
                _owner: owner,
                confirm_close: false,
                allow_close: false,
                profiler,
            }))
        }),
    )?;
    Ok(())
}
