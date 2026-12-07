import { mount, signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";
import { memoryBackend } from "nsh-device-info/memory";

const backend = memoryBackend({
  model: { identifier: "iPhone16,2", name: null },
  osVersion: { major: 18, minor: 1, full: "18.1" },
  appInfo: {
    appName: "Notes",
    packageName: "dev.supernsh.notes",
    version: "2.3.4",
    buildNumber: "234",
    buildSignature: null,
    installerStore: null,
  },
});
const info = new DeviceInfo(backend);

const model = signal("reading");
const version = signal("reading");
const app = signal("reading");
const status = signal("idle");

function codeOf(error: unknown): string {
  return asDeviceInfoError(error).code;
}

function refresh() {
  status.set("reading");
  info.deviceModel().then(
    (value) => model.set(value.identifier ?? "no model"),
    (error: unknown) => model.set(codeOf(error)),
  );
  info.osVersion().then(
    (value) => version.set(`${value.major}.${value.minor}`),
    (error: unknown) => version.set(codeOf(error)),
  );
  info.appInfo().then(
    (value) => app.set(`${value.appName} ${value.version}`),
    (error: unknown) => app.set(codeOf(error)),
  );
  status.set("read");
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-device-info</Text>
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
