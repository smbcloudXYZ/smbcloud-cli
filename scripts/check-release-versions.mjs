import { existsSync, readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";

const repoRoot = resolve(import.meta.dirname, "..");
const expectedVersion = readFileSync(resolve(repoRoot, "crates/cli/Cargo.toml"), "utf8")
  .match(/^version\s*=\s*"([^"]+)"/m)?.[1];

if (!expectedVersion) {
  throw new Error("Unable to determine the release version from crates/cli/Cargo.toml");
}

const mismatches = [];

function read(path) {
  return readFileSync(resolve(repoRoot, path), "utf8");
}

function check(path, actualVersion) {
  if (actualVersion !== expectedVersion) {
    mismatches.push(`${path}: ${actualVersion ?? "missing"} (expected ${expectedVersion})`);
  }
}

function cargoPackageVersion(path) {
  return read(path).match(/^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m)?.[1];
}

for (const directory of ["crates", "sdk/gems"]) {
  const directoryPath = resolve(repoRoot, directory);
  for (const entry of readdirSync(directoryPath, { withFileTypes: true })) {
    if (!entry.isDirectory()) {
      continue;
    }

    const candidates = [
      `${directory}/${entry.name}/Cargo.toml`,
      ...readdirSync(resolve(directoryPath, entry.name), { withFileTypes: true })
        .filter((nestedEntry) => nestedEntry.isDirectory())
        .map((nestedEntry) => `${directory}/${entry.name}/${nestedEntry.name}/Cargo.toml`),
    ];

    for (const candidate of candidates) {
      if (existsSync(resolve(repoRoot, candidate))) {
        const version = cargoPackageVersion(candidate);
        if (version) {
          check(candidate, version);
        }
      }
    }
  }
}

for (const match of read("Cargo.toml").matchAll(
  /^([\w-]+)\s*=\s*\{\s*version\s*=\s*"([^"]+)"\s*,\s*path\s*=\s*"crates\//gm,
)) {
  check(`Cargo.toml workspace dependency ${match[1]}`, match[2]);
}

for (const path of [
  "sdk/gems/auth/lib/auth/version.rb",
  "sdk/gems/email/lib/email/version.rb",
  "sdk/gems/model/lib/model/version.rb",
]) {
  check(path, read(path).match(/VERSION\s*=\s*['"]([^'"]+)['"]/)?.[1]);
}

// The Ruby gems link the smbcloud-* crates from crates.io. Their requirement
// must be the release's major.minor, or a gem can silently wrap an older crate.
const [expectedMajor, expectedMinor] = expectedVersion.split(".");
const expectedRequirement = `${expectedMajor}.${expectedMinor}`;
for (const path of [
  "sdk/gems/auth/ext/auth/Cargo.toml",
  "sdk/gems/email/ext/email/Cargo.toml",
  "sdk/gems/model/ext/model/Cargo.toml",
]) {
  for (const match of read(path).matchAll(/^(smbcloud-[\w-]+)\s*=\s*\{\s*version\s*=\s*"([^"]+)"/gm)) {
    if (match[2] !== expectedRequirement) {
      mismatches.push(`${path} dependency ${match[1]}: ${match[2]} (expected ${expectedRequirement})`);
    }
  }
}

const npmPackage = JSON.parse(read("packaging/npm/smbcloud-cli/package.json"));
check("packaging/npm/smbcloud-cli/package.json", npmPackage.version);

const sdkNpmPackage = JSON.parse(read("sdk/npm/smbcloud-auth/package.json"));
check("sdk/npm/smbcloud-auth/package.json", sdkNpmPackage.version);

const npmLock = JSON.parse(read("packaging/npm/smbcloud-cli/package-lock.json"));
check("packaging/npm/smbcloud-cli/package-lock.json", npmLock.version);
check("packaging/npm/smbcloud-cli/package-lock.json packages root", npmLock.packages?.[""]?.version);

const npmXcrsPackage = JSON.parse(read("packaging/npm/xcrs/package.json"));
check("packaging/npm/xcrs/package.json", npmXcrsPackage.version);

const npmXcrsLock = JSON.parse(read("packaging/npm/xcrs/package-lock.json"));
check("packaging/npm/xcrs/package-lock.json", npmXcrsLock.version);
check("packaging/npm/xcrs/package-lock.json packages root", npmXcrsLock.packages?.[""]?.version);

for (const path of ["packaging/mcp/server.json", "packaging/mcp/server-xcrs.json"]) {
  const server = JSON.parse(read(path));
  check(path, server.version);
  for (const [index, packageEntry] of (server.packages ?? []).entries()) {
    check(`${path} package ${index + 1}`, packageEntry.version);
  }
}

check(
  "packaging/openai/smbcloud/plugin.json",
  JSON.parse(read("packaging/openai/smbcloud/plugin.json")).version,
);

check(
  "packaging/claude/smbcloud/.claude-plugin/plugin.json",
  JSON.parse(read("packaging/claude/smbcloud/.claude-plugin/plugin.json")).version,
);

check(
  "packaging/nuget/smbcloud-cli/SmbCloud.Cli.csproj",
  read("packaging/nuget/smbcloud-cli/SmbCloud.Cli.csproj").match(/<PackageVersion>([^<]+)<\/PackageVersion>/)?.[1],
);
check(
  "packaging/nuget/xcrs/Xcrs.csproj",
  read("packaging/nuget/xcrs/Xcrs.csproj").match(/<PackageVersion>([^<]+)<\/PackageVersion>/)?.[1],
);
check(
  "sdk/gems/email/Gemfile.lock",
  read("sdk/gems/email/Gemfile.lock").match(/smbcloud-email \(([^)]+)\)/)?.[1],
);

// The Claude and OpenAI plugins are one smbCloud plugin listed in two
// directories, so they must agree on identity and on the hosted server.
const claudePlugin = JSON.parse(read("packaging/claude/smbcloud/.claude-plugin/plugin.json"));
const openaiPlugin = JSON.parse(read("packaging/openai/smbcloud/plugin.json"));
const claudeServers = JSON.parse(read("packaging/claude/smbcloud/.mcp.json")).mcpServers ?? {};
const openaiServers = JSON.parse(read("packaging/openai/smbcloud/mcp.json")).mcpServers ?? {};
const pluginMismatches = [];
const expectPlugin = (label, claudeValue, openaiValue, expected) => {
  if (claudeValue !== expected || openaiValue !== expected) {
    pluginMismatches.push(`${label}: Claude ${claudeValue ?? "missing"}, OpenAI ${openaiValue ?? "missing"} (expected ${expected})`);
  }
};
expectPlugin("name", claudePlugin.name, openaiPlugin.name, "smbcloud");
expectPlugin(
  "display name",
  claudePlugin.displayName,
  openaiPlugin.extensions?.["com.openai"]?.interface?.displayName,
  "smbCloud",
);
expectPlugin("MCP server URL", claudeServers.smbcloud?.url, openaiServers.smbcloud?.url, "https://api.smbcloud.xyz/v1/mcp");
const claudeKeywords = (claudePlugin.keywords ?? []).join(", ");
const openaiKeywords = (openaiPlugin.keywords ?? []).join(", ");
if (claudeKeywords !== openaiKeywords) {
  pluginMismatches.push(`keywords: Claude [${claudeKeywords}], OpenAI [${openaiKeywords}]`);
}
if (Object.keys(openaiServers).join() !== "smbcloud") {
  pluginMismatches.push("the OpenAI plugin must bundle exactly one MCP server, smbcloud");
}
if (Object.keys(claudeServers).sort().join() !== "smbcloud,smbcloud-cli") {
  pluginMismatches.push("the Claude plugin must bundle exactly smbcloud and smbcloud-cli");
}
checkCliServer("the Claude plugin CLI server", claudeServers["smbcloud-cli"]);

// A plugin that runs the CLI from npm pins an exact version and raises it by
// hand. Its marketplace or directory follows main, which moves before a
// release's npm packages exist, so the pin must already be published and is not
// synced with releases.
function checkCliServer(label, server) {
  const [, spec] = server?.args ?? [];
  const pin = spec?.match(/^@smbcloud\/cli@(\d+)\.(\d+)\.(\d+)$/);
  if (server?.command !== "npx" || !pin || server.args.join(" ") !== `-y ${spec} --mcp`) {
    pluginMismatches.push(`${label} must run: npx -y @smbcloud/cli@<exact version> --mcp`);
    return;
  }
  const pinned = pin.slice(1).map(Number);
  const release = expectedVersion.split(".").map(Number);
  const firstDifference = pinned.findIndex((part, index) => part !== release[index]);
  if (firstDifference !== -1 && pinned[firstDifference] > release[firstDifference]) {
    pluginMismatches.push(`${label} pins ${pinned.join(".")}, newer than ${expectedVersion}`);
  }
}

// The Codex marketplace also lists the local CLI server. It is a second plugin
// because OpenAI's public directory takes only the hosted one.
check(
  "packaging/codex/smbcloud-cli/plugin.json",
  JSON.parse(read("packaging/codex/smbcloud-cli/plugin.json")).version,
);
const codexServers = JSON.parse(read("packaging/codex/smbcloud-cli/mcp.json")).mcpServers ?? {};
if (Object.keys(codexServers).join() !== "smbcloud-cli") {
  pluginMismatches.push("the Codex CLI plugin must bundle exactly one MCP server, smbcloud-cli");
}
checkCliServer("the Codex CLI plugin", codexServers["smbcloud-cli"]);

if (pluginMismatches.length > 0) {
  console.error("The plugin manifests are wrong:");
  for (const mismatch of pluginMismatches) {
    console.error(`- ${mismatch}`);
  }
}

if (mismatches.length > 0) {
  console.error(`Release version mismatch detected for ${expectedVersion}:`);
  for (const mismatch of mismatches) {
    console.error(`- ${mismatch}`);
  }
}

if (mismatches.length > 0 || pluginMismatches.length > 0) {
  process.exit(1);
}

console.log(`All release artifacts use version ${expectedVersion}.`);
