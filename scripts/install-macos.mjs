import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, rename, rm, stat } from "node:fs/promises";
import { homedir } from "node:os";
import { resolve, join } from "node:path";
const root = resolve(import.meta.dirname, "..");
const source = join(
  root,
  "src-tauri/target/release/bundle/macos/College Companion.app",
);
const applications = join(homedir(), "Applications");
const target = join(applications, "College Companion.app");
const identifier = "dev.manuelr.college-companion";
const plist = (path, key) =>
  execFileSync(
    "/usr/libexec/PlistBuddy",
    ["-c", `Print :${key}`, join(path, "Contents/Info.plist")],
    { encoding: "utf8" },
  ).trim();
if (
  process.platform !== "darwin" ||
  plist(source, "CFBundleIdentifier") !== identifier
)
  throw new Error("Build the production macOS app first.");
const processes = execFileSync("/bin/ps", ["-axo", "command="], {
  encoding: "utf8",
});
if (
  processes
    .split("\n")
    .some((line) => line.trim().endsWith("/Contents/MacOS/college-companion"))
)
  throw new Error(
    "Quit College Companion before replacing its app bundle. Your drafts will be preserved.",
  );
execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", source]);
await mkdir(applications, { recursive: true });
const staging = await mkdtemp(
  join(applications, ".College-Companion-install-"),
);
const staged = join(staging, "College Companion.app");
const backup = join(staging, "previous.app");
let savedPrevious = false;
let cleanup = true;
try {
  execFileSync("/usr/bin/ditto", [source, staged]);
  execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", staged]);
  let existing = false;
  try {
    await stat(target);
    existing = true;
  } catch (e) {
    if (e.code !== "ENOENT") throw e;
  }
  if (existing) {
    if (plist(target, "CFBundleIdentifier") !== identifier)
      throw new Error(
        "Applications contains another app with this name; nothing was replaced.",
      );
    await rename(target, backup);
    savedPrevious = true;
  }
  try {
    await rename(staged, target);
  } catch (error) {
    if (savedPrevious) {
      try {
        await rename(backup, target);
      } catch {
        cleanup = false;
        throw new Error(
          `The previous app is preserved at ${backup}. Restore it before trying again.`,
        );
      }
    }
    throw error;
  }
  if (savedPrevious) await rm(backup, { recursive: true });
  // Remove only development bundles owned by this repository after replacement.
  for (const relative of [
    "src-tauri/target/release/bundle/macos/College Companion.app",
    "src-tauri/target/debug/bundle/macos/College Companion.app",
    "src-tauri/target/debug/bundle/macos/College Companion Test.app",
  ]) {
    const path = join(root, relative);
    let exists = false;
    try {
      await stat(path);
      exists = true;
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
    }
    if (
      exists &&
      [identifier, `${identifier}.testing`].includes(
        plist(path, "CFBundleIdentifier"),
      )
    )
      await rm(path, { recursive: true });
  }
  console.log(
    `Installed ${plist(target, "CFBundleShortVersionString")}: ${target}`,
  );
} finally {
  if (cleanup) await rm(staging, { recursive: true, force: true });
}
