import { mount, signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";

const info = new DeviceInfo();
const report = signal("");

async function answer<T>(read: () => Promise<T>): Promise<T | string> {
  try {
    return await read();
  } catch (error) {
    return asDeviceInfoError(error).code;
  }
}

Promise.all([
  answer(() => info.deviceModel()),
  answer(() => info.osVersion()),
  answer(() => info.appInfo()),
]).then(([model, osVersion, appInfo]) => report.set(JSON.stringify({ os: info.os(), model, osVersion, appInfo })));

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="report" class="text-foreground">{report()}</Text>
      <Text testID="state" class="text-foreground">{report() === "" ? "reading" : "answered"}</Text>
    </View>
  );
}

mount(App);
