import { readFile, copyFile, mkdtemp, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";

const pkg = JSON.parse(await readFile("package.json", "utf8"));
const config = JSON.parse(await readFile("src-tauri/tauri.conf.json", "utf8"));
const cargo = await readFile("src-tauri/Cargo.toml", "utf8");
if (
  pkg.version !== config.version ||
  !cargo.includes(`version = "${pkg.version}"`)
)
  throw new Error("App versions must match before publishing.");
const repo = process.env.GITHUB_REPOSITORY || "manuelrdev/college-companion";
if (repo !== "manuelrdev/college-companion")
  throw new Error("Unexpected release repository.");
const tag = `v${pkg.version}`;
const target =
  process.env.GITHUB_SHA ||
  execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const directory =
  process.env.COLLEGE_COMPANION_BUNDLE_DIR ||
  "src-tauri/target/aarch64-apple-darwin/release/bundle/macos";
const arch = process.env.COLLEGE_COMPANION_RELEASE_ARCH || "aarch64";
if (arch !== "aarch64")
  throw new Error("Only the validated Apple Silicon release is supported.");
const asset = `College-Companion_${arch}.app.tar.gz`;
const temporary = await mkdtemp(join(tmpdir(), "college-companion-release-"));
try {
  await copyFile(
    join(directory, "College Companion.app.tar.gz"),
    join(temporary, asset),
  );
  await copyFile(
    join(directory, "College Companion.app.tar.gz.sig"),
    join(temporary, `${asset}.sig`),
  );
  // Keep the release a draft until both assets have uploaded successfully.
  execFileSync(
    "gh",
    [
      "release",
      "create",
      tag,
      "--repo",
      repo,
      "--target",
      target,
      "--draft",
      "--title",
      `College Companion ${pkg.version}`,
      "--notes-file",
      "docs/release-notes.txt",
    ],
    { stdio: "inherit" },
  );
  execFileSync(
    "gh",
    [
      "release",
      "upload",
      tag,
      "--repo",
      repo,
      join(temporary, asset),
      join(temporary, `${asset}.sig`),
    ],
    { stdio: "inherit" },
  );
  execFileSync(
    "gh",
    ["release", "edit", tag, "--repo", repo, "--draft=false", "--latest"],
    { stdio: "inherit" },
  );
} finally {
  await rm(temporary, { recursive: true, force: true });
}
