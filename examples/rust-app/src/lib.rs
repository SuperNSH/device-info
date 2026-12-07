use nsh_base::theme;
use nsh_core::element::desktop::window;
use nsh_core::prelude::*;
use nsh_device_info::DeviceInfo;

#[native_module("rust-app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    window().id("main").content(|| screen(DeviceInfo::new()))
}

pub fn screen(info: DeviceInfo) -> impl IntoElement {
    let owner = Owner::current();
    let model = signal("reading".to_owned());
    let inflight = stored(None::<Spawned<()>>);
    let refresh = move || {
        let info = info.clone();
        let task = owner.run(|| {
            spawn(async move {
                let text = match info.device_model().await {
                    Ok(model) => model
                        .identifier
                        .unwrap_or_else(|| "no model identifier".to_owned()),
                    Err(error) => error.code().to_owned(),
                };
                model.set(text);
            })
        });
        drop(inflight.replace(Some(task)));
    };
    refresh();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_6()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(text("nsh-device-info"))
        .child(text(move || model.get()))
        .child(
            view()
                .test_id("refresh")
                .role(AccessibilityRole::Button)
                .label("Refresh")
                .on_press(move || refresh())
                .child(text("Refresh")),
        )
}
