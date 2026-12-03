export interface Model {
  identifier: string | null;
  name: string | null;
}

export interface OsVersion {
  major: number;
  minor: number;
  full: string | null;
}

export interface AppInfo {
  appName: string;
  packageName: string;
  version: string;
  buildNumber: string;
  buildSignature: string | null;
  installerStore: string | null;
}

export type Os = "ios" | "android" | "macos" | "windows" | "linux" | "web";
