# College Companion delivery rules

The owner wants macOS first, Google Gemini instead of Grok, one installed app version, and manual updates through Settings → Check update.

- For every distributable app change, run `pnpm release:version patch` (or minor for a feature milestone), update `docs/release-notes.txt`, validate, commit, and push to main. The macOS workflow publishes a signed private GitHub release after validation. Watch it finish and verify release assets exist before declaring delivery complete.
- The signing private key lives outside this repository at `~/.tauri/college-companion.key` and in the repository's `TAURI_SIGNING_PRIVATE_KEY` Actions secret. Never print, commit, or rotate it casually. Only the public key belongs in app configuration.
- Keep one production app at `~/Applications/College Companion.app`. For a local bootstrap replacement, quit the current app safely, run `pnpm app:install`, reopen that canonical app, and verify the installed version and user data. The installer removes only known repository-owned superseded bundles after a successful replacement. For normal updates use Settings → Check update → Update & restart.
- Always restart after installing; leaving the old process running does not deliver the new build. Do not interrupt an active reply without saving/stopping it first.
- Never delete learner vaults, settings, Keychain entries, or local usage/history as app-version cleanup. Do not scan unrelated folders and delete similarly named applications. Keep old private GitHub releases as recovery artifacts; the installed app is replaced in place.
- Private release access uses the owner's existing GitHub CLI sign-in on this Mac. No GitHub token may enter the webview, source, logs, or release artifacts. Native commands expose only fixed release paths for `manuelrdev/college-companion`.
