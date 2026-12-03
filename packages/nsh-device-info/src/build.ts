import type { Os, AppInfo } from "./types";
import { asDeviceInfoError } from "./errors";

export interface BuildInfo {
  readonly id: string | null;
  readonly name: string | null;
  readonly version: string | null;
  readonly build: number | null;
}

export function appInfoFromBuild(build: BuildInfo): AppInfo {
  return {
    appName: build.name ?? "",
    packageName: build.id ?? "",
    version: build.version ?? "",
    buildNumber: build.build === null ? "" : String(build.build),
    buildSignature: null,
    installerStore: null,
  };
}

const BUILD_SOURCE_OS: readonly Os[] = ["web", "linux"];

export async function appInfoWithBuildFallback(
  native: () => Promise<AppInfo>,
  os: Os,
  build: () => BuildInfo,
): Promise<AppInfo> {
  try {
    return await native();
  } catch (error) {
    const coded = asDeviceInfoError(error);
    if (coded.code === "ERR_DEVICE_INFO_NOT_AVAILABLE" && BUILD_SOURCE_OS.includes(os)) {
      return appInfoFromBuild(build());
    }
    throw coded;
  }
}
