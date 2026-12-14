import { execFileSync } from "node:child_process";
import { homedir } from "node:os";
import { join } from "node:path";
import { existsSync } from "node:fs";

export function checkIdentity(details: string) {
  if (!/^Identifier=com\.hadhwaryu\.hemanwhisper$/m.test(details))
    throw Error("Unexpected bundle identifier");
  const team = details.match(/^TeamIdentifier=([A-Z0-9]+)$/m)?.[1];
  if (!team || !/^Authority=Developer ID Application: /m.test(details))
    throw Error(
      "A Developer ID Application signature is required. Keep the installed app intact.",
    );
  return team;
}

export function requirementArgs(requirement: string, candidate: string) {
  return ["--verify", "-R=" + requirement, candidate];
}

function inspect(path: string) {
  execFileSync("/usr/bin/codesign", ["--verify", "--strict", "--deep", path]);
  const result = Bun.spawnSync([
    "/usr/bin/codesign",
    "-d",
    "--verbose=4",
    "-r-",
    path,
  ]);
  if (!result.success) throw Error("Cannot inspect signature");
  const details = result.stderr.toString() + "\n" + result.stdout.toString();
  const team = checkIdentity(details);
  const requirement = details.match(/^designated => (.+)$/m)?.[1];
  if (!requirement) throw Error("Missing designated requirement");
  return { team, requirement };
}

if (import.meta.main) {
  const installed = join(homedir(), "Applications", "Heman Whisper.app");
  const candidate = process.argv[2];
  if (!candidate) throw Error("Supply the candidate .app path");
  const next = inspect(candidate);
  if (existsSync(installed)) {
    const previous = inspect(installed);
    if (previous.team !== next.team) throw Error("Signing team changed");
    execFileSync(
      "/usr/bin/codesign",
      requirementArgs(previous.requirement, candidate),
    );
  }
  execFileSync("/usr/sbin/spctl", ["--assess", "--type", "execute", candidate]);
  console.log(
    "Signature checks passed. Launch from Finder and verify real dictation after installation.",
  );
}
