# Working on this project

GitHub holds the project. The computer keeps only the installed app, and a copy of the project while something is being changed.

## Each change

1. `git clone https://github.com/Chakradebest/claude-remote-workstation.git`, then `npm ci`
2. Make the change, and try it with `npm run app`
3. Test it: see Development in the [README](../README.md)
4. Commit and `git push`
5. For a new version, raise it in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, build the installers and publish them as a GitHub release
6. Install the new version, check that it opens, then delete the copy of the project

For a larger change, make a branch first with `git switch -c <name>`. Never force-push.

## Free up space

These folders can be made again and are never in Git:

| Folder | Size | Made again by |
|---|---|---|
| `src-tauri/target` | up to 4 GB | the next build, in 1 to 3 minutes |
| `node_modules` | about 200 MB | `npm ci` |
| `dist`, `test-output` | a few MB | the next build or test |

Remove the largest with `cargo clean --manifest-path src-tauri/Cargo.toml`. Cargo and npm keep their downloads in their own caches, so nothing large is downloaded again.

`installers` isn't in Git either. Publish its files as a GitHub release before you delete it.

Before you delete a whole copy of the project, `git status` must show nothing to commit, and `git log origin/main..` must show nothing.

## What isn't in Git

- Your devices, notes and settings. They are in the app's data folder: see the README.
- Secrets. The project needs no keys or environment variables. `WORKSTATION_DATA_DIR` is optional, and used by the tests to keep away from your data.
