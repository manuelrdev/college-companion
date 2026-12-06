import { readFile, writeFile } from "node:fs/promises";
const kind = process.argv[2] || "patch";
if (!["patch", "minor", "major"].includes(kind))
  throw new Error("Choose patch, minor, or major.");
const pkg = JSON.parse(await readFile("package.json", "utf8"));
const numbers = pkg.version.split(".").map(Number);
const index = { major: 0, minor: 1, patch: 2 }[kind];
numbers[index]++;
for (let i = index + 1; i < 3; i++) numbers[i] = 0;
const version = numbers.join(".");
for (const path of ["package.json", "src-tauri/tauri.conf.json"]) {
  const value = JSON.parse(await readFile(path, "utf8"));
  value.version = version;
  await writeFile(path, `${JSON.stringify(value, null, 2)}\n`);
}
for (const path of ["src-tauri/Cargo.toml", "src-tauri/Cargo.lock"]) {
  const value = await readFile(path, "utf8");
  await writeFile(
    path,
    value.replace(
      /(name = "college-companion"\nversion = ")[^"]+/,
      `$1${version}`,
    ),
  );
}
const app = "src/app/App.tsx";
await writeFile(
  app,
  (await readFile(app, "utf8")).replace(
    /appVersion: "[^"]+"/,
    `appVersion: "${version}"`,
  ),
);
console.log(`App version: ${version}`);
