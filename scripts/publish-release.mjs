import {
  readFile,
  writeFile,
  copyFile,
  mkdtemp,
  rm,
  readdir,
} from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import { releasePackages, releaseManifest } from "./release-manifest.mjs";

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
const gh = (args) => execFileSync("gh", args, { stdio: "inherit" });
// Manual reruns never replace an existing signed release or its recovery assets.
try {
  const existing = execFileSync(
    "gh",
    [
      "release",
      "view",
      tag,
      "--repo",
      repo,
      "--json",
      "isDraft,targetCommitish,assets",
    ],
    { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] },
  );
  const release = JSON.parse(existing);
  const expected = [
    ...releasePackages.flatMap((p) => [p.asset, `${p.asset}.sig`]),
    "latest.json",
  ];
  if (
    !release.isDraft &&
    expected.every((name) => release.assets.some((a) => a.name === name))
  ) {
    console.log(`Complete release ${tag} already exists; preserving it.`);
    process.exit(0);
  }
  throw new Error(
    "An incomplete release already exists. Inspect it before retrying; no assets were overwritten.",
  );
} catch (error) {
  if (!error.status) throw error;
}
const temporary = await mkdtemp(join(tmpdir(), "college-companion-release-"));
try {
  const packages = [];
  const uploads = [];
  for (const spec of releasePackages) {
    const directory = join("release-artifacts", spec.directory);
    const files = (await readdir(directory)).filter((name) =>
      name.endsWith(spec.suffix),
    );
    if (files.length !== 1)
      throw new Error(`Expected one ${spec.platform} package.`);
    const source = files[0];
    const signature = (
      await readFile(join(directory, `${source}.sig`), "utf8")
    ).trim();
    await copyFile(join(directory, source), join(temporary, spec.asset));
    await copyFile(
      join(directory, `${source}.sig`),
      join(temporary, `${spec.asset}.sig`),
    );
    uploads.push(
      join(temporary, spec.asset),
      join(temporary, `${spec.asset}.sig`),
    );
    packages.push({ ...spec, signature });
  }
  const manifest = releaseManifest(
    pkg.version,
    await readFile("docs/release-notes.txt", "utf8"),
    packages,
  );
  await writeFile(
    join(temporary, "latest.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
  );
  uploads.push(join(temporary, "latest.json"));
  gh([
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
  ]);
  gh(["release", "upload", tag, "--repo", repo, ...uploads]);
  gh(["release", "edit", tag, "--repo", repo, "--draft=false", "--latest"]);
} finally {
  await rm(temporary, { recursive: true, force: true });
}
