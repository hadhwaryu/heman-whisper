import { mkdtempSync, realpathSync, rmdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { checkIdentity } from "./mac-update";

function run(tool: string, ...args: string[]) {
  const result = Bun.spawnSync([tool, ...args]);
  const stderr = result.stderr.toString();
  if (!result.success)
    throw Error(`${tool} failed: ${stderr || result.stdout.toString()}`);
  return { stdout: result.stdout.toString().trim(), stderr };
}

export function checkArtifact(details: string, team: string, app: boolean) {
  if (app) {
    if (checkIdentity(details) !== team) throw Error("Unexpected app team");
    if (!/^CodeDirectory .*flags=0x[\da-f]+\([^)]*\bruntime\b/m.test(details))
      throw Error("Missing hardened runtime");
  } else if (
    !/^Authority=Developer ID Application: /m.test(details) ||
    details.match(/^TeamIdentifier=([A-Z0-9]+)$/m)?.[1] !== team
  )
    throw Error("Unexpected disk image signer");
}

function inspect(path: string, team: string, app: boolean) {
  run(
    "/usr/bin/codesign",
    "--verify",
    "--strict",
    ...(app ? ["--deep"] : []),
    path,
  );
  checkArtifact(
    run("/usr/bin/codesign", "-d", "--verbose=4", path).stderr,
    team,
    app,
  );
  run("/usr/bin/xcrun", "stapler", "validate", path);
  run(
    "/usr/sbin/spctl",
    "--assess",
    "--type",
    ...(app ? ["execute"] : ["open", "--context", "context:primary-signature"]),
    path,
  );
}

export function verifyImage(file: string, team: string, version: string) {
  if (!file?.endsWith(".dmg") || !/^[A-Z0-9]{10}$/.test(team) || !version)
    throw Error(
      "Usage: bun scripts/public-beta.ts <file.dmg> <Apple team ID> <expected version>",
    );
  const image = resolve(file);
  inspect(image, team, false);
  const mount = mkdtempSync(join(tmpdir(), "whisperpace-beta-"));
  let mounted = false;
  try {
    run(
      "/usr/bin/hdiutil",
      "attach",
      "-readonly",
      "-nobrowse",
      "-noautoopen",
      "-mountpoint",
      mount,
      image,
    );
    mounted = true;
    const app = join(realpathSync(mount), "WhisperPace.app");
    if (realpathSync(app) !== app) throw Error("Unexpected app link");
    inspect(app, team, true);
    const read = (key: string) =>
      run(
        "/usr/bin/plutil",
        "-extract",
        key,
        "raw",
        "-o",
        "-",
        join(app, "Contents/Info.plist"),
      ).stdout;
    if (read("CFBundleShortVersionString") !== version)
      throw Error("Unexpected app version");
    const binary = read("CFBundleExecutable");
    if (!binary || binary.includes("/")) throw Error("Invalid executable name");
    run(
      "/usr/bin/lipo",
      join(app, "Contents/MacOS", binary),
      "-verify_arch",
      "arm64",
    );
  } finally {
    if (mounted) run("/usr/bin/hdiutil", "detach", mount);
    rmdirSync(mount);
  }
  return run("/usr/bin/shasum", "-a", "256", image).stdout;
}

if (import.meta.main)
  console.log(verifyImage(process.argv[2], process.argv[3], process.argv[4]));
