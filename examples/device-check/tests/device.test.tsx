import { expect, open, test } from "nsh/test";

const APP_ID = "dev.supernsh.deviceinfo.check";
const DEVELOPMENT_HOST = "com.longbridge.nsh.host";

test(
  "the real backend answers on this platform",
  async () => {
    const app = await open("../App.tsx");
    await app.waitFor("text:answered", { timeout: 60000 });
    const raw = app.texts().find((text) => text.startsWith("{")) ?? "{}";
    console.log("DEVICE_REPORT " + raw);
    const { os, model, osVersion, appInfo } = JSON.parse(raw);
    const wrong: string[] = [];
    const check = (what: string, held: boolean) => {
      if (!held) wrong.push(what);
    };
    const mobile = os === "ios" || os === "android";
    const filled = (value: unknown) => typeof value === "string" && value !== "";

    check("deviceModel answers", typeof model === "object");
    check("osVersion answers", typeof osVersion === "object");
    check("appInfo answers", typeof appInfo === "object");

    if (os !== "web") {
      check("the model has an identifier", filled(model.identifier));
      check("the OS version has a major number", osVersion.major > 0);
      check("the OS version has a full string", filled(osVersion.full));
    }
    if (os === "android") check("Android names the device", filled(model.name));
    if (os !== "android" && os !== "macos") check("there is no model name", model.name === null);

    check("appName is the app's", appInfo.appName === "Device info check");
    check("version is the app's", appInfo.version === "1.2.3");
    check("buildNumber is the app's", appInfo.buildNumber === "45");
    check("packageName is the OS's or the app's id", appInfo.packageName === (mobile ? DEVELOPMENT_HOST : APP_ID));

    if (os === "android") {
      check("Android has a signing digest", /^[0-9A-F]{64}$/.test(appInfo.buildSignature ?? ""));
      const installer = osVersion.major >= 30 ? "com.android.shell" : null;
      check("Android names the installer of an adb install", appInfo.installerStore === installer);
    } else {
      check("an unsigned or ad-hoc build has no signature", appInfo.buildSignature === null);
      const installer = os === "ios" ? "com.apple.simulator" : null;
      check("installerStore matches the install", appInfo.installerStore === installer);
    }

    expect(wrong).toEqual([]);
    await app.close();
  },
  240000,
);
