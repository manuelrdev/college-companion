// Signed updater packages. Each one needs a minisign `.sig` and appears in latest.json.
export const releasePackages = [
  {
    platform: "darwin-aarch64",
    directory: "darwin-aarch64",
    suffix: ".app.tar.gz",
    asset: "College-Companion_aarch64.app.tar.gz",
  },
  {
    platform: "windows-x86_64",
    directory: "windows-x86_64",
    suffix: "-setup.exe",
    asset: "College-Companion_x64-setup.exe",
  },
];
// First-install downloads that are not updater payloads. The Windows setup.exe
// is both, so only the macOS disk image is listed here.
export const releaseInstallers = [
  {
    platform: "darwin-aarch64",
    directory: "darwin-aarch64",
    suffix: ".dmg",
    asset: "College-Companion_aarch64.dmg",
  },
];
export function releaseAssetNames() {
  return [
    ...releaseInstallers.map((p) => p.asset),
    ...releasePackages.flatMap((p) => [p.asset, `${p.asset}.sig`]),
    "latest.json",
  ];
}
// Every asset a complete release must carry. Extra or missing names fail.
export function assertCompleteRelease(names) {
  const expected = releaseAssetNames();
  const missing = expected.filter((name) => !names.includes(name));
  if (missing.length)
    throw new Error(`The release is missing: ${missing.join(", ")}.`);
  const duplicates = names.filter((name, i) => names.indexOf(name) !== i);
  if (duplicates.length)
    throw new Error(`The release repeats: ${duplicates.join(", ")}.`);
  return expected;
}
// Pick the one built file for a spec from a recursive artifact listing.
export function selectBuiltFile(files, spec) {
  const matches = files.filter(
    (file) =>
      file.endsWith(spec.suffix) && !file.endsWith(`${spec.suffix}.sig`),
  );
  if (matches.length !== 1)
    throw new Error(
      `Expected one ${spec.platform} ${spec.suffix} file, found ${matches.length}.`,
    );
  return matches[0];
}
export function releaseManifest(version, notes, packages, date = new Date()) {
  if (!/^\d+\.\d+\.\d+$/.test(version))
    throw new Error("Only stable release versions can be published.");
  const expected = releasePackages.map((p) => p.platform);
  if (
    packages.length !== expected.length ||
    expected.some(
      (platform) =>
        packages.filter((p) => p.platform === platform).length !== 1,
    )
  )
    throw new Error("Both platform packages are required before publishing.");
  return {
    version,
    notes,
    pub_date: date.toISOString(),
    platforms: Object.fromEntries(
      packages.map((p) => {
        const spec = releasePackages.find(
          (item) => item.platform === p.platform,
        );
        if (p.asset !== spec.asset || !p.signature.trim())
          throw new Error("The release package or signature is invalid.");
        return [
          p.platform,
          {
            signature: p.signature.trim(),
            url: `https://github.com/manuelrdev/college-companion/releases/download/v${version}/${spec.asset}`,
          },
        ];
      }),
    ),
  };
}
