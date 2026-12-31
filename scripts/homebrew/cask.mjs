// The Homebrew cask for DressCost, as text. Pure (no I/O) so it can be
// unit-tested; the publisher (publish.mjs) fills in the version and checksums.

/** The DMG names on the GitHub Release, per Homebrew arch. */
export const dmgNames = (version) => ({
    arm: `DressCost-${version}-Apple-Silicon.dmg`,
    intel: `DressCost-${version}-Intel.dmg`,
});

const SHA = /^[0-9a-f]{64}$/;

/** Casks/dresscost.rb for a version, given the SHA-256 of each release DMG. */
export function renderCask({ version, sha256, owner, repo }) {
    if (!/^\d+\.\d+\.\d+$/.test(version)) {
        throw new Error(`Not a version: ${version}`);
    }
    for (const arch of ['arm', 'intel']) {
        if (!SHA.test(sha256?.[arch] ?? '')) {
            throw new Error(`Not a SHA-256 for ${arch}: ${sha256?.[arch]}`);
        }
    }
    const home = `https://github.com/${owner}/${repo}`;
    const id = 'com.dresscost.desktop';
    return `cask "dresscost" do
  arch arm: "Apple-Silicon", intel: "Intel"

  version "${version}"
  sha256 arm:   "${sha256.arm}",
         intel: "${sha256.intel}"

  url "${home}/releases/download/v#{version}/DressCost-#{version}-#{arch}.dmg"
  name "DressCost"
  desc "Garment costing, pricing and sales tracking for small fashion businesses"
  homepage "${home}"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on :macos

  app "DressCost.app"

  # DressCost is signed ad hoc, not with an Apple Developer ID, so macOS
  # refuses to open a downloaded copy. Clear the "downloaded" flag brew sets.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/DressCost.app"]
  end

  zap trash: [
    "~/Library/Application Support/${id}",
    "~/Library/Caches/${id}",
    "~/Library/Preferences/${id}.plist",
    "~/Library/Saved Application State/${id}.savedState",
    "~/Library/WebKit/${id}",
  ]

  caveats <<~EOS
    Installed the DressCost build for #{arch} Macs (DressCost-#{version}-#{arch}.dmg).

    Your data and backups are kept when you upgrade or uninstall. \`--zap\` deletes the
    data (not the backups in Documents/DressCost Backups): back up first.
  EOS
end
`;
}

/** README for the tap repository (shown on its GitHub page). */
export function renderTapReadme({ owner, repo, appRepo }) {
    // brew drops the "homebrew-" prefix from tap names.
    const tap = `${owner}/${repo.toLowerCase().replace(/^homebrew-/, '')}`;
    return `# Homebrew tap for DressCost

[DressCost](https://github.com/${owner}/${appRepo}) works out what garments cost to make and sell, and tracks what is sold. For macOS (Apple Silicon and Intel).

\`\`\`sh
brew tap ${tap}
brew trust ${tap}
brew install --cask dresscost
\`\`\`

Update with \`brew upgrade --cask dresscost\`. Remove with \`brew uninstall --cask dresscost\`
(add \`--zap\` to also delete your DressCost data; make a backup first).

The cask in \`Casks/dresscost.rb\` is updated by \`npm run brew:publish\` in the
DressCost repository whenever a new version is released. Don't edit it by hand.
`;
}
