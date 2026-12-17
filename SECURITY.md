# Windows security and privacy

Review [what the app accesses](https://openskydive.live/privacy) and the [terms of use](https://openskydive.live/terms) before connecting an account. In Mission Control, open **Safety & privacy** to check your current capture scope and speech settings. For a first run use the scripted demo with a blank document.

## Report a concern

Check [Security](https://github.com/sumitttt4/openskydive/security) for a private reporting option. If unavailable, open an issue requesting a private contact method with no sensitive details. Never post credentials, private screenshots, recordings, diagnostic archives or reproduction details that could put others at risk. Include the app version, Windows version and affected feature in your private report.

## Before installing

Use the [download page](https://openskydive.live/download). For a stable release, confirm Windows reports a valid publisher signature and compare the SHA-256 hash with the release checksums. Do not bypass browser or Windows warnings. Unsigned drafts are only for isolated testing.

## Release maintainers

1. In [Actions secrets](https://github.com/sumitttt4/openskydive/settings/secrets/actions), configure one signing method from [release.yml](.github/workflows/release.yml). For Azure signing set AZURE_TENANT_ID, AZURE_CLIENT_ID, AZURE_CLIENT_SECRET, AZURE_SIGNING_ENDPOINT, AZURE_SIGNING_ACCOUNT and AZURE_SIGNING_PROFILE. Alternatively configure WINDOWS_CERTIFICATE (base64 PFX) and WINDOWS_CERTIFICATE_PASSWORD. Keep signing material out of source control, logs and chat.
2. Run [Release Windows Installers](https://github.com/sumitttt4/openskydive/actions/workflows/release.yml) manually on main. Require the signed artifact and a passing signed installation check. A green unsigned build is insufficient. In-app updater signing uses a separate key.
3. Complete [Windows verification](WINDOWS-VERIFICATION.md) on the candidate. Tag the exact tested revision with the matching desktop version. Confirm the published EXE, MSI, checksums and WINDOWS-SIGNED.txt. Verify the [release API](https://openskydive.live/api/release) and installer redirect while signed out.
