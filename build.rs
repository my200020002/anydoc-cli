fn main() {
    // Embed icon.ico into the executable's resource section so Windows Explorer,
    // the desktop and the taskbar show our icon instead of the default one.
    // This is separate from Options::icon(), which only sets the runtime window icon.
    if let Err(e) = winres::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile()
    {
        eprintln!("warning: failed to embed Windows icon: {e}");
    }
}
