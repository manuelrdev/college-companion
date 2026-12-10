import { test } from "node:test";
import assert from "node:assert/strict";
import { releaseManifest, releasePackages } from "./release-manifest.mjs";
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
