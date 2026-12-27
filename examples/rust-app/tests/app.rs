use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use nsh_core::prelude::*;
use nsh_device_info::{DeviceInfo, MockBackend, Model};
use nsh_engine::{Clock, EngineConfig, Root};
use nsh_testing::Headless;

static FAKE: OnceLock<MockBackend> = OnceLock::new();

fn fake() -> MockBackend {
    FAKE.get_or_init(MockBackend::new).clone()
}

#[component]
pub fn TestApp() -> impl IntoElement {
    rust_app::screen(DeviceInfo::with_backend(Arc::new(fake())))
}

#[test]
fn the_model_renders_and_refreshes_with_the_mock_backend() -> Result<(), String> {
    let backend = fake();
    backend.set_device_model(Ok(Model {
        identifier: Some("iPhone16,2".to_owned()),
        name: None,
    }));

    let config = EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<TestApp>())
    };
    let mut app = Headless::start(config).map_err(|e| format!("the engine did not start: {e}"))?;
    app.wait_for("iPhone16,2")?;

    backend.set_device_model(Ok(Model {
        identifier: Some("SM-S928B".to_owned()),
        name: None,
    }));
    app.press("id:refresh").map_err(|e| e.to_string())?;
    app.wait_for("SM-S928B")?;
    Ok(())
}

#[component]
pub fn AppInfoProbe() -> impl IntoElement {
    let answer = signal("reading".to_owned());
    let inflight = stored(None::<Spawned<()>>);
    let task = spawn(async move {
        let line = match DeviceInfo::new().app_info().await {
            Ok(app) => format!(
                "{} / {} / {} / {}",
                app.app_name, app.package_name, app.version, app.build_number
            ),
            Err(error) => error.code().to_owned(),
        };
        answer.set(line);
    });
    drop(inflight.replace(Some(task)));
    view().child(text(move || answer.get()))
}

#[test]
fn a_rust_app_reads_its_app_info_from_the_engine() -> Result<(), String> {
    let mut built = nsh_core::platform::AppInfo::default();
    built.id = Some("dev.supernsh.probe".to_owned());
    built.name = Some("Probe".to_owned());
    built.version = Some("1.2.3".to_owned());
    built.build = Some(45);
    built.development = true;

    let config = EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<AppInfoProbe>().app_info(built))
    };
    let mut app = Headless::start(config).map_err(|e| format!("the engine did not start: {e}"))?;
    app.wait_for("text:Probe / dev.supernsh.probe / 1.2.3 / 45")?;
    Ok(())
}
