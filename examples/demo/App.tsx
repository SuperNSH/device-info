import { mount, signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo, type AppInfo, type Model, type OsVersion } from "nsh-device-info";
import { rustBackend } from "nsh-device-info/rust";

const info = new DeviceInfo(rustBackend());

const model = signal("Reading the device model");
const version = signal("Reading the OS version");
const app = signal("Reading the app info");
const status = signal("Reading device information");

function codeOf(error: unknown): string {
  return asDeviceInfoError(error).code;
}

function modelText(value: Model): string {
  if (value.identifier === null) return "No model identifier";
  return value.name === null ? value.identifier : `${value.identifier} (${value.name})`;
}

function versionText(value: OsVersion): string {
  return value.full ?? `${value.major}.${value.minor}`;
}

function appText(value: AppInfo): string {
  const name = value.appName || value.packageName || "Unknown app";
  return `${name} ${value.version} (${value.buildNumber})`;
}

async function read(operation: () => Promise<string>): Promise<string> {
  try {
    return await operation();
  } catch (error) {
    return codeOf(error);
  }
}

function refresh() {
  status.set("Reading device information");
  Promise.all([
    read(() => info.deviceModel().then(modelText)),
    read(() => info.osVersion().then(versionText)),
    read(() => info.appInfo().then(appText)),
  ]).then(([device, system, application]) => {
    model.set(device);
    version.set(system);
    app.set(application);
    status.set(`Read on ${info.os()}`);
  });
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-device-info demo</Text>
      <Text testID="model" class="text-foreground">{model()}</Text>
      <Text testID="os" class="text-foreground">{version()}</Text>
      <Text testID="app" class="text-foreground">{app()}</Text>
      <Text testID="status" class="text-foreground">{status()}</Text>
      <Text testID="refresh" role="button" onPress={refresh} class="rounded-(--radius) bg-muted px-3 py-2">
        Refresh
      </Text>
    </View>
  );
}

refresh();
mount(App);
