# Working on this project

GitHub holds the project. The copy on a computer is for the work at hand.

## Each change

1. `git pull`
2. `npm ci`, only if `package-lock.json` changed
3. Make the change, and try it with `npm run app`
4. Test it: see Development in the [README](../README.md)
5. Commit and `git push`

For a larger change, make a branch first with `git switch -c <name>`. Never force-push.

## Free up space

These folders can be made again and are never in Git:

| Folder | Size | Made again by |
|---|---|---|
| `src-tauri/target` | up to 4 GB | the next build, in 1 to 3 minutes |
| `node_modules` | about 200 MB | `npm ci` |
| `dist`, `test-output` | a few MB | the next build or test |

Remove the largest with `cargo clean --manifest-path src-tauri/Cargo.toml`. Cargo and npm keep their downloads in their own caches, so nothing large is downloaded again.

`installers` isn't in Git either. Keep it, or publish the files as a GitHub release.

Before you delete a whole copy of the project, `git status` must show nothing to commit, and `git log origin/main..` must show nothing.

## What isn't in Git

- Your devices, notes and settings. They are in the app's data folder: see the README.
- Secrets. The project needs no keys or environment variables. `WORKSTATION_DATA_DIR` is optional, and used by the tests to keep away from your data.
