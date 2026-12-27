import { expect, test as it } from "nsh/test";
import { DeviceInfoError, appInfoFromBuild, appInfoWithBuildFallback } from "nsh-device-info";
import type { AppInfo, BuildInfo, Os } from "nsh-device-info";

const build = { id: "dev.supernsh.notes", name: "Notes", version: "2.3.0", build: 42 };
const nothing = { id: null, name: null, version: null, build: null };
const unavailable = async (): Promise<AppInfo> => {
  throw new DeviceInfoError("ERR_DEVICE_INFO_NOT_AVAILABLE");
};
const host: AppInfo = {
  appName: "Host",
  packageName: "host",
  version: "0.1.0",
  buildNumber: "1",
  buildSignature: "AB",
  installerStore: "store",
};
const answered = (app: AppInfo, os: Os, built: BuildInfo) => appInfoWithBuildFallback(async () => app, os, () => built);
const SYSTEMS: Os[] = ["ios", "android", "macos", "windows", "linux", "web"];

it("build metadata becomes app info with the empty string for a missing key", () => {
  expect(appInfoFromBuild(build)).toEqual({
    appName: "Notes",
    packageName: "dev.supernsh.notes",
    version: "2.3.0",
    buildNumber: "42",
    buildSignature: null,
    installerStore: null,
  });
  expect(appInfoFromBuild(nothing)).toEqual({
    appName: "",
    packageName: "",
    version: "",
    buildNumber: "",
    buildSignature: null,
    installerStore: null,
  });
});

it("a platform with no source answers from the build", async () => {
  for (const os of SYSTEMS) {
    const info = await appInfoWithBuildFallback(unavailable, os, () => build);
    expect(info).toEqual(appInfoFromBuild(build));
  }
});

it("no source and no build stays not available", async () => {
  await expect(appInfoWithBuildFallback(unavailable, "linux", () => nothing)).rejects.toMatchObject({
    code: "ERR_DEVICE_INFO_NOT_AVAILABLE",
  });
});

it("a release build keeps the platform answer", async () => {
  expect(await answered(host, "macos", { ...build, development: false })).toEqual(host);
});

it("a development build reports the app, not its host", async () => {
  expect(await answered(host, "macos", { ...build, development: true })).toEqual({
    appName: "Notes",
    packageName: "host",
    version: "2.3.0",
    buildNumber: "42",
    buildSignature: "AB",
    installerStore: "store",
  });
});

it("windows takes the package name from the app id", async () => {
  expect(await answered(host, "windows", build)).toEqual({ ...host, packageName: "dev.supernsh.notes" });
});

it("fields the platform left empty come from the build", async () => {
  const storeOnly = { ...appInfoFromBuild(nothing), installerStore: "flatpak" };
  expect(await answered(storeOnly, "linux", build)).toEqual({ ...appInfoFromBuild(build), installerStore: "flatpak" });
});

it("a backend failure is not hidden by the build", async () => {
  await expect(
    appInfoWithBuildFallback(
      async () => {
        throw new DeviceInfoError("ERR_DEVICE_INFO_BACKEND");
      },
      "web",
      () => build,
    ),
  ).rejects.toMatchObject({ code: "ERR_DEVICE_INFO_BACKEND" });
});
