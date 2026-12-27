import { signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";

const info = new DeviceInfo();
const summary = signal("reading");

Promise.all([info.deviceModel(), info.osVersion(), info.appInfo()]).then(
  ([model, os, app]) =>
    summary.set([model.identifier ?? "unknown model", os.full ?? "unknown OS", app.version].join(" / ")),
  (error: unknown) => summary.set(asDeviceInfoError(error).code),
);

export function AboutRow() {
  return (
    <View class="flex-1 p-4">
      <Text>{summary()}</Text>
    </View>
  );
}
