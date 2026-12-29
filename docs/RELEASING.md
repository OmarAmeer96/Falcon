# Making a release

## Once: the key that signs updates

Falcon installs an update by itself only when it was signed with a key that only you have. GitHub never
sees that key, so someone who got into the repository or its releases still couldn't make Falcon run
their program. Until the key exists, Falcon tells about new versions and opens the release page.

On your own computer (Windows 10 and 11 have `ssh-keygen`), in PowerShell:

```
ssh-keygen -t ed25519 -f "$HOME\falcon-update-key" -C falcon-update
```

It asks for a passphrase: choose one and keep it in your password manager. You get two files:

| File | What to do with it |
| --- | --- |
| `falcon-update-key` | **The private key.** Keep it on your computer and one copy somewhere offline (a USB stick). Never put it in the repository, in a GitHub secret, in a chat or in a cloud folder. |
| `falcon-update-key.pub` | The public key. Replace the text in `release/update-key.pub` with its one line, and commit that. |

Builds made after that commit know the key. If you lose the private key, make a new one the same way:
versions that know the old key then need one update by hand. If someone else gets it, do that at once.

## Each release

1. Put the version in the commit message, for example `[release v0.4.2]`. The `windows` workflow builds and
   tests it. It also makes `Falcon-update.json`: version, file name, size and SHA-256 of the installer.
2. Point `release/publish.json` at that run. The `publish` workflow makes the pre-release.
3. Download `Falcon-update.json` and the installer from the release. Check that the version is right, and that the
   installer is the one you mean to publish (`Get-FileHash Falcon-0.4.2-setup.exe` gives the SHA-256 in the file).
4. Sign it (it asks for the passphrase):

   ```
   ssh-keygen -Y sign -f "$HOME\falcon-update-key" -n falcon-update Falcon-update.json
   ```

5. Add the new file `Falcon-update.json.sig` to the release (Edit release, then drop the file in).

From then on Falcon offers "Install and restart". It refuses a release without the signature, with
another file, or with an older version number.
