# Publishing the extension

Every release attaches `grizzly-<version>.vsix`, built by `.github/workflows/release.yml`. Publishing it to the extension stores is a manual step until the tokens below are stored as repository secrets.

## One-time setup

1. **Visual Studio Marketplace**: sign in at <https://marketplace.visualstudio.com/manage> with a Microsoft account and create the publisher `leviguilherme` (the `publisher` field of `package.json`). Create a personal access token in Azure DevOps with the scope **Marketplace > Manage**.
2. **Open VSX** (used by VSCodium and Cursor): sign in at <https://open-vsx.org> with GitHub, sign the publisher agreement, create an access token, then create the namespace once with `npx ovsx create-namespace leviguilherme -p <token>`.

## Publishing a release

From the release's `.vsix`:

```console
$ npx @vscode/vsce publish --packagePath grizzly-<version>.vsix -p <marketplace token>
$ npx ovsx publish grizzly-<version>.vsix -p <open vsx token>
```

Never commit a token. To automate this step later, store them as the secrets `VSCE_PAT` and `OVSX_PAT` and add a job to `release.yml` that runs the two commands for final releases only.
