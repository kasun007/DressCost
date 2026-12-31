import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dmgNames, renderCask, renderTapReadme } from './cask.mjs';

const sha256 = { arm: 'a'.repeat(64), intel: 'b'.repeat(64) };
const args = { version: '1.2.0', sha256, owner: 'kasun007', repo: 'DressCost' };

test('cask points at both release DMGs with their checksums', () => {
    const c = renderCask(args);
    assert.match(c, /^cask "dresscost" do\n {2}arch arm: "Apple-Silicon", intel: "Intel"/);
    assert.match(c, /version "1\.2\.0"/);
    assert.match(c, /sha256 arm: {3}"a{64}",\n {9}intel: "b{64}"/);
    assert.match(
        c,
        /url "https:\/\/github\.com\/kasun007\/DressCost\/releases\/download\/v#\{version\}\/DressCost-#\{version\}-#\{arch\}\.dmg"/,
    );
    assert.match(c, /app "DressCost\.app"/);
    assert.match(
        c,
        /postflight do\n.*"\/usr\/bin\/xattr",\n.*args: \["-dr", "com\.apple\.quarantine", "#\{appdir\}\/DressCost\.app"\]\n {2}end/,
    );
    assert.ok(c.endsWith('end\n'));
});

test('the URL arch names match the release DMG names', () => {
    const c = renderCask(args);
    const names = dmgNames('1.2.0');
    for (const [arch, label] of c.match(/arch arm: "(.+)", intel: "(.+)"/).slice(1).entries()) {
        const name = names[arch === 0 ? 'arm' : 'intel'];
        assert.equal(name, `DressCost-1.2.0-${label}.dmg`);
    }
});

test('cask inputs are checked', () => {
    assert.throws(() => renderCask({ ...args, version: 'v1.2' }));
    assert.throws(() => renderCask({ ...args, sha256: { arm: 'abc', intel: sha256.intel } }));
    assert.throws(() => renderCask({ ...args, sha256: { arm: sha256.arm } }));
});

test('tap README has the install commands', () => {
    assert.match(
        renderTapReadme({ owner: 'kasun007', repo: 'homebrew-dresscost', appRepo: 'DressCost' }),
        /brew tap kasun007\/dresscost\nbrew trust kasun007\/dresscost\nbrew install --cask dresscost/,
    );
});
