// Local development only. Release updates still require mac-update.ts.
import { installedApps } from "./installed-apps";
import { execFileSync } from "node:child_process";
import { X509Certificate } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const id = "com.hadhwaryu.hemanwhisper";
function requirement(pin: string) {
  if (!/^[A-F0-9]{40}$/i.test(pin))
    throw Error("Invalid local signing certificate fingerprint");
  return `identifier "${id}" and certificate leaf = H"${pin}"`;
}
export function verifyLocalIdentity(pin: string, actual: string) {
  if (
    actual.replace(/H"([a-fA-F0-9]{40})"/, (s) => s.toUpperCase()) !==
    requirement(pin.toUpperCase())
  )
    throw Error("Local signing requirement changed");
  return true;
}
function run(...args: string[]) {
  return execFileSync("/usr/bin/codesign", args, {
    encoding: "utf8",
    timeout: 120000,
  });
}
function verify(path: string, pin: string) {
  run("--verify", "--strict", "--deep", "-R=" + requirement(pin), path);
  const details = Bun.spawnSync(["/usr/bin/codesign", "-dr-", path]);
  if (!details.success) throw Error("Cannot read local signature");
  const dr =
    (details.stdout.toString() + "\n" + details.stderr.toString()).match(
      /^designated => (.+)$/m,
    )?.[1] ?? "";
  verifyLocalIdentity(pin, dr);
}
if (import.meta.main) {
  const cert = new X509Certificate(
    readFileSync(
      join(homedir(), "Library/Application Support", id, "signing/local.pem"),
    ),
  );
  const pin = cert.fingerprint.replaceAll(":", "");
  const path = realpathSync(process.argv[3]);
  if (process.argv[2] === "sign") {
    if (path !== resolve("src-tauri/target/local/next/WhisperPace.app"))
      throw Error("Sign only the staged development app");
    const bundle = execFileSync(
      "/usr/libexec/PlistBuddy",
      ["-c", "Print :CFBundleIdentifier", join(path, "Contents/Info.plist")],
      { encoding: "utf8" },
    ).trim();
    if (bundle !== id) throw Error("Wrong bundle");
    run("--verify", "--strict", "--deep", path);
    run(
      "--force",
      "--sign",
      pin,
      "--timestamp=none",
      "--options",
      "runtime",
      "--entitlements",
      "src-tauri/Entitlements.plist",
      "-r=designated => " + requirement(pin),
      path,
    );
  } else if (process.argv[2] === "update") {
    const apps = installedApps(join(homedir(), "Applications"));
    if (!apps.length) throw Error("No installed app to verify");
    for (const installed of apps) verify(installed, pin);
  } else if (process.argv[2] !== "verify")
    throw Error("Expected sign, verify or update");
  verify(path, pin);
  console.log("Local WhisperPace signature verified", cert.fingerprint256);
}
