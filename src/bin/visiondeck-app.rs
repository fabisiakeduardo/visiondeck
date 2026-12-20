use std::process::Command;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

fn main() -> wry::Result<()> {
    // Ensure background daemon is running
    let _ = Command::new("systemctl")
        .args(["--user", "start", "visiondeckd.service"])
        .status();

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("VisionDeck — Rise Mode Vision 01 Studio")
        .with_inner_size(LogicalSize::new(1340.0, 860.0))
        .with_min_inner_size(LogicalSize::new(980.0, 660.0))
        .build(&event_loop)
        .expect("Falha ao criar janela nativa VisionDeck");

    let _webview = WebViewBuilder::new()
        .with_url("http://127.0.0.1:57111")
        .with_background_color((9, 11, 18, 255))
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
