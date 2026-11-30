# Security

## Reporting a problem

Please report security problems privately through GitHub:
[Report a vulnerability](https://github.com/S4kr0s/EasyLauncher/security/advisories/new).
Don't open a public issue for them. You'll get an answer within a week.

## Supported versions

Only the latest release gets fixes. EasyLauncher updates itself, so most players are on it.

## What EasyLauncher protects

- **Updates** are signed with a minisign key that only the release workflow can use; the app refuses an
  update whose signature doesn't match the public key built into it.
- **Pack files** are checked against the SHA-1 and size in the pack manifest before they are used.
- **Microsoft sign-in** uses the device-code flow in your browser; EasyLauncher never sees your password.
  Tokens are stored in the EasyLauncher data folder on your computer.
- EasyLauncher has no server of its own and sends no analytics. The full list of hosts it contacts is in
  the README under Privacy.
