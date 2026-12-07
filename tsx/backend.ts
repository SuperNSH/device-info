import type { AppInfo, Model, OsVersion } from "./types";

export interface DeviceInfoBackend {
  deviceModel(): Promise<Model>;
  osVersion(): Promise<OsVersion>;
  appInfo(): Promise<AppInfo>;
}
