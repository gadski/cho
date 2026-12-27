# Security

## Report a problem

Please report security problems privately, not in a public issue: [report a vulnerability](https://github.com/gadski/cho/security/advisories/new). You need a GitHub account.

Say which version of cho you use, what can happen, and how to make it happen. If a certain book file causes it, describe the file or attach a small one that you made yourself.

cho is a small project, so an answer can take some days.

## Versions

Only the [latest version](https://github.com/gadski/cho/releases/latest) gets fixes.

## What matters most

- A book that runs code, reaches the network, or reads other files on the Mac. cho treats every book as untrusted.
- A book that makes the assistant do anything except answer.
- An API key that ends up anywhere except the macOS Keychain and requests to Anthropic.
