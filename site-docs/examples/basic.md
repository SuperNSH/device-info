---
title: About screen
summary: A screen that shows the model, OS and app version, with a refresh button.
---

## The screen

```tsx
import { mount, signal, Text, View } from "nsh";
import { asDeviceInfoError, DeviceInfo } from "nsh-device-info";

const info = new DeviceInfo();
const model = signal("");
const system = signal("");
const app = signal("");

function codeOf(error: unknown) {
  return asDeviceInfoError(error).code;
}

function refresh() {
  info.deviceModel().then(
    (value) => model.set(value.identifier ?? "unknown model"),
    (error: unknown) => model.set(codeOf(error)),
  );
  info.osVersion().then(
    (value) => system.set(info.os() + " " + (value.full ?? "unknown")),
    (error: unknown) => system.set(codeOf(error)),
  );
  info.appInfo().then(
    (value) => app.set(value.appName + " " + value.version),
    (error: unknown) => app.set(codeOf(error)),
  );
}

export function AboutScreen() {
  refresh();
  return (
    <View class="flex-1 gap-3 p-4">
      <Text>{model()}</Text>
      <Text>{system()}</Text>
      <Text>{app()}</Text>
      <Text role="button" onPress={refresh}>Refresh</Text>
    </View>
  );
}

mount(AboutScreen);
```

The [demo app](https://github.com/SuperNSH/device-info/blob/master/examples/demo/App.tsx) does the same with `rustBackend` passed in.
