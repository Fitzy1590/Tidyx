import { getVersion } from "@tauri-apps/api/app";
import { check } from "@tauri-apps/plugin-updater";
import { errMessage } from "./ipc";
import { useUI } from "./ui";

/**
 * Looks for a newer signed release. A launch check stays quiet unless an update exists
 * or the user asked for it (`manual`). Outside Tauri (browser mock) the check fails quietly.
 */
export async function checkForUpdate(manual: boolean): Promise<void> {
  const ui = useUI.getState();
  let update: Awaited<ReturnType<typeof check>>;
  try {
    update = await check();
  } catch (e) {
    if (manual) ui.say(`Update check failed: ${errMessage(e)}`, true);
    return;
  }
  if (!update) {
    if (manual) ui.say(`TidyX ${await getVersion()} is up to date`);
    return;
  }
  const ok = await ui.confirm({
    title: `Install TidyX ${update.version}?`,
    body: `You have ${update.currentVersion}. The installer downloads, then TidyX closes while it installs.`,
    ok: "Install",
  });
  if (!ok) return;
  try {
    await update.downloadAndInstall();
  } catch (e) {
    ui.say(`Update failed: ${errMessage(e)}`, true);
  }
}
