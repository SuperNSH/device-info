import type { Os, AppInfo } from "./types";
import { asDeviceInfoError } from "./errors";

export interface BuildInfo {
  readonly id: string | null;
  readonly name: string | null;
  readonly version: string | null;
  readonly build: number | null;
  readonly development?: boolean;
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

function knowsNothing(build: BuildInfo): boolean {
  return build.id === null && build.name === null && build.version === null && build.build === null;
}

function fill(platform: string, built: string | null, builtWins: boolean): string {
  return built !== null && (builtWins || platform === "") ? built : platform;
}

export async function appInfoWithBuildFallback(
  native: () => Promise<AppInfo>,
  os: Os,
  build: () => BuildInfo,
): Promise<AppInfo> {
  let app: AppInfo;
  try {
    app = await native();
  } catch (error) {
    const coded = asDeviceInfoError(error);
    if (coded.code !== "ERR_DEVICE_INFO_NOT_AVAILABLE") throw coded;
    const built = build();
    if (knowsNothing(built)) throw coded;
    return appInfoFromBuild(built);
  }
  const built = build();
  const development = built.development === true;
  const number = built.build === null ? null : String(built.build);
  return {
    ...app,
    appName: fill(app.appName, built.name, development),
    packageName: fill(app.packageName, built.id, os === "windows"),
    version: fill(app.version, built.version, development),
    buildNumber: fill(app.buildNumber, number, development),
  };
}
