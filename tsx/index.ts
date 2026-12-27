import { platform } from "nsh";
import type { DeviceInfoBackend } from "./backend";
import { rustBackend } from "./rust";
import type { AppInfo, Model, Os, OsVersion } from "./types";

export class DeviceInfo {
  private readonly backend: DeviceInfoBackend;

  constructor(backend: DeviceInfoBackend = rustBackend()) {
    this.backend = backend;
  }

  os(): Os {
    return platform.os;
  }

  supportedOs(): Os | null {
    return platform.os;
  }

  deviceModel(): Promise<Model> {
    return this.backend.deviceModel();
  }

  osVersion(): Promise<OsVersion> {
    return this.backend.osVersion();
  }

  appInfo(): Promise<AppInfo> {
    return this.backend.appInfo();
  }
}

export { type DeviceInfoBackend } from "./backend";
export { appInfoFromBuild, appInfoWithBuildFallback, type BuildInfo } from "./build";
export { DeviceInfoError, asDeviceInfoError, deviceInfoError, type DeviceInfoErrorCode } from "./errors";
export { memoryBackend, type MemoryBackend, type MemoryDeviceInfoConfig } from "./memory";
export { rustBackend } from "./rust";
export { type AppInfo, type Model, type Os, type OsVersion } from "./types";
