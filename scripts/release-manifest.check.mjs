import { test } from "node:test";
import assert from "node:assert/strict";
import {
  assertCompleteRelease,
  releaseAssetNames,
  releaseInstallers,
  releaseManifest,
  releasePackages,
  selectBuiltFile,
} from "./release-manifest.mjs";
const packages = releasePackages.map((p) => ({
  ...p,
  signature: "synthetic-signature",
}));
test("release manifest publishes both platform packages under the fixed repository", () => {
  const manifest = releaseManifest("0.7.0", "Notes", packages);
  assert.deepEqual(Object.keys(manifest.platforms), [
    "darwin-aarch64",
    "windows-x86_64",
  ]);
  assert.match(
    manifest.platforms["windows-x86_64"].url,
    /\/v0\.7\.0\/College-Companion_x64-setup\.exe$/,
  );
  assert.equal(
    manifest.platforms["windows-x86_64"].signature,
    "synthetic-signature",
  );
});
test("release refuses missing, duplicate, unsigned, unexpected, or prerelease packages", () => {
  assert.throws(() => releaseManifest("0.7.0", "", packages.slice(0, 1)));
  assert.throws(() => releaseManifest("0.7.0", "", [packages[0], packages[0]]));
  assert.throws(() =>
    releaseManifest("0.7.0", "", [
      packages[0],
      { ...packages[1], signature: "" },
    ]),
  );
  assert.throws(() =>
    releaseManifest("0.7.0", "", [
      packages[0],
      { ...packages[1], asset: "other.exe" },
    ]),
  );
  assert.throws(() => releaseManifest("0.7.0-beta.1", "", packages));
});
test("every release carries the dmg, both signed updater packages, and latest.json", () => {
  assert.deepEqual(releaseAssetNames(), [
    "College-Companion_aarch64.dmg",
    "College-Companion_aarch64.app.tar.gz",
    "College-Companion_aarch64.app.tar.gz.sig",
    "College-Companion_x64-setup.exe",
    "College-Companion_x64-setup.exe.sig",
    "latest.json",
  ]);
  assert.doesNotThrow(() => assertCompleteRelease(releaseAssetNames()));
  assert.throws(
    () =>
      assertCompleteRelease(
        releaseAssetNames().filter((n) => !n.endsWith(".dmg")),
      ),
    /College-Companion_aarch64\.dmg/,
  );
  assert.throws(() =>
    assertCompleteRelease([...releaseAssetNames(), "latest.json"]),
  );
});
test("built files are found inside bundle subfolders without picking signatures", () => {
  const files = [
    "release-artifacts/darwin-aarch64/macos/College Companion.app.tar.gz",
    "release-artifacts/darwin-aarch64/macos/College Companion.app.tar.gz.sig",
    "release-artifacts/darwin-aarch64/dmg/College Companion_0.9.0_aarch64.dmg",
  ];
  assert.equal(
    selectBuiltFile(files, releasePackages[0]),
    "release-artifacts/darwin-aarch64/macos/College Companion.app.tar.gz",
  );
  assert.equal(
    selectBuiltFile(files, releaseInstallers[0]),
    "release-artifacts/darwin-aarch64/dmg/College Companion_0.9.0_aarch64.dmg",
  );
  assert.throws(() => selectBuiltFile(files.slice(1, 2), releasePackages[0]));
  assert.throws(() =>
    selectBuiltFile([...files, "other/second.dmg"], releaseInstallers[0]),
  );
});
