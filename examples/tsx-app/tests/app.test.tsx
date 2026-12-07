import { open, test } from "nsh/test";

test("the screen opens with the seeded device and reads it again on refresh", async () => {
  const app = await open("../App.tsx");
  await app.waitFor("text:nsh-device-info");
  await app.waitFor("text:Notes 2.3.4");
  await app.press("id:refresh");
  await app.waitFor("text:iPhone16,2");
});
