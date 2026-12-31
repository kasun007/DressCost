#!/usr/bin/env node
// Publish DressCost to Homebrew, so it installs with
//
//   brew tap kasun007/dresscost && brew trust kasun007/dresscost && brew install --cask dresscost
//
// For the current version (src-tauri/tauri.conf.json) this:
//   1. checks the GitHub Release vX.Y.Z exists;
//   2. uploads the Apple Silicon and Intel DMGs to it, unless they're already there;
//   3. downloads each DMG back from GitHub and takes its SHA-256, so the cask
//      matches exactly what users download;
//   4. writes Casks/dresscost.rb in <owner>/homebrew-dresscost through the
//      GitHub API. With --create-tap it creates that repository first.
//
// Needs the GitHub CLI, logged in (`gh auth login`). Build the DMGs first:
//   npx tauri build --bundles dmg
//   npx tauri build --target x86_64-apple-darwin --bundles dmg

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
    copyFileSync,
    existsSync,
    mkdtempSync,
    readFileSync,
    rmSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { dmgNames, renderCask, renderTapReadme } from './cask.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const TARGET = 'src-tauri/target.noindex';
const CASK_PATH = 'Casks/dresscost.rb';
const TAP_NAME = 'homebrew-dresscost';

/** Where Tauri builds each DMG. */
const builtDmg = (arch, version) =>
    arch === 'arm'
        ? `${TARGET}/release/bundle/dmg/DressCost_${version}_aarch64.dmg`
        : `${TARGET}/x86_64-apple-darwin/release/bundle/dmg/DressCost_${version}_x64.dmg`;

const HELP = `Usage: npm run brew:publish [-- options]

  --dry-run      Show the cask that would be published; change nothing
  --create-tap   Create the tap repository <owner>/${TAP_NAME} if it doesn't exist
  --replace-dmg  Re-upload the DMGs even if the release already has them
  -h, --help     This help`;

function parseArgs(argv) {
    const o = { dryRun: false, createTap: false, replaceDmg: false, help: false };
    for (const a of argv) {
        if (a === '--dry-run') o.dryRun = true;
        else if (a === '--create-tap') o.createTap = true;
        else if (a === '--replace-dmg') o.replaceDmg = true;
        else if (a === '-h' || a === '--help') o.help = true;
        else throw new Error(`Unknown option ${a}\n\n${HELP}`);
    }
    return o;
}

const run = (cmd, args, opts = {}) =>
    execFileSync(cmd, args, {
        cwd: ROOT,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
        ...opts,
    })?.trim() ?? '';
const ok = (cmd, args) => {
    try {
        run(cmd, args);
        return true;
    } catch {
        return false;
    }
};
const sha256 = (file) =>
    createHash('sha256').update(readFileSync(file)).digest('hex');
const step = (msg) => console.log(`\n▸ ${msg}`);

/** "owner/repo" from a GitHub remote URL (https or ssh). */
function githubRepo(url) {
    const m = url.match(/github\.com[:/]([^/]+)\/([^/]+?)(?:\.git)?$/);
    if (!m) throw new Error(`origin isn't a GitHub repository: ${url}`);
    return [m[1], m[2]];
}

async function main() {
    const o = parseArgs(process.argv.slice(2));
    if (o.help) return console.log(HELP);

    if (!ok('gh', ['auth', 'status'])) {
        throw new Error("The GitHub CLI isn't logged in. Run: gh auth login");
    }
    const [owner, repo] = githubRepo(run('git', ['remote', 'get-url', 'origin']));
    const appRepo = `${owner}/${repo}`;
    const tapRepo = `${owner}/${TAP_NAME}`;

    const { version } = JSON.parse(
        readFileSync(path.join(ROOT, 'src-tauri/tauri.conf.json'), 'utf8'),
    );
    const tag = `v${version}`;
    const names = dmgNames(version);
    console.log(`DressCost ${version} → Homebrew tap ${tapRepo}`);

    step(`Release ${tag}`);
    let assets = [];
    try {
        assets = JSON.parse(
            run('gh', ['release', 'view', tag, '-R', appRepo, '--json', 'assets']),
        ).assets.map((a) => a.name);
    } catch {
        const msg = `There's no GitHub Release ${tag} yet. Make one first: gh release create ${tag}`;
        if (!o.dryRun) throw new Error(msg);
        console.log(`  ! ${msg}`);
    }

    const digests = {};
    for (const arch of ['arm', 'intel']) {
        const asset = names[arch];
        const local = path.join(ROOT, builtDmg(arch, version));
        const onGithub = assets.includes(asset);
        if (onGithub && !o.replaceDmg) console.log(`  Already has ${asset}`);
        else if (!existsSync(local)) {
            throw new Error(`${builtDmg(arch, version)} not found. Build it first.`);
        } else if (o.dryRun) {
            console.log(`  Would upload ${builtDmg(arch, version)} as ${asset}`);
        } else {
            // The release names the DMGs by Mac, so upload a renamed copy.
            const tmp = mkdtempSync(path.join(tmpdir(), 'dresscost-brew-'));
            try {
                copyFileSync(local, path.join(tmp, asset));
                run(
                    'gh',
                    ['release', 'upload', tag, path.join(tmp, asset), '-R', appRepo,
                        ...(onGithub ? ['--clobber'] : [])],
                    { stdio: ['ignore', 'inherit', 'inherit'] },
                );
            } finally {
                rmSync(tmp, { recursive: true, force: true });
            }
            console.log(`  Uploaded ${asset}`);
        }

        if (o.dryRun && !onGithub) {
            digests[arch] = existsSync(local) ? sha256(local) : '0'.repeat(64);
            continue;
        }
        const tmp = mkdtempSync(path.join(tmpdir(), 'dresscost-brew-'));
        try {
            run('gh', ['release', 'download', tag, '-R', appRepo, '-p', asset, '-D', tmp]);
            digests[arch] = sha256(path.join(tmp, asset));
        } finally {
            rmSync(tmp, { recursive: true, force: true });
        }
        console.log(`  ${asset}: ${digests[arch]}`);
    }

    const cask = renderCask({ version, sha256: digests, owner, repo });
    if (o.dryRun) {
        const line = '─'.repeat(60);
        console.log(`\n${line}\n${cask}${line}\nDry run: nothing was published.`);
        return;
    }

    step(`Tap ${tapRepo}`);
    if (!ok('gh', ['repo', 'view', tapRepo, '--json', 'name'])) {
        if (!o.createTap) {
            throw new Error(
                `${tapRepo} doesn't exist. Run again with --create-tap to create it (a public repository).`,
            );
        }
        run('gh', ['repo', 'create', tapRepo, '--public', '--description',
            'Homebrew tap for DressCost, garment costing for macOS']);
        console.log('  Created');
        putFile(tapRepo, 'README.md',
            renderTapReadme({ owner, repo: TAP_NAME, appRepo: repo }), 'Add the README');
    }
    const changed = putFile(tapRepo, CASK_PATH, cask, `dresscost ${version}`);
    console.log(
        changed
            ? `  Updated ${CASK_PATH} to ${version}`
            : `  ${CASK_PATH} is already at ${version}`,
    );

    const tap = `${owner}/dresscost`;
    console.log(
        `\n✓ Install with: brew tap ${tap} && brew trust ${tap} && brew install --cask dresscost`,
    );
}

/** Create or update a file through the GitHub contents API. False if unchanged. */
function putFile(repoName, file, content, message) {
    let existing = null;
    try {
        existing = JSON.parse(run('gh', ['api', `repos/${repoName}/contents/${file}`]));
    } catch {
        // a new file
    }
    if (existing && Buffer.from(existing.content, 'base64').toString('utf8') === content) {
        return false;
    }
    const body = {
        message,
        content: Buffer.from(content).toString('base64'),
        ...(existing ? { sha: existing.sha } : {}),
    };
    run('gh', ['api', '-X', 'PUT', `repos/${repoName}/contents/${file}`, '--input', '-'], {
        input: JSON.stringify(body),
        stdio: ['pipe', 'pipe', 'pipe'],
    });
    return true;
}

main().catch((e) => {
    console.error(`\n✗ ${e.message}`);
    process.exit(1);
});
