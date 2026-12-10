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
