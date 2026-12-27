# Signing cho with Apple

cho has no Apple certificate yet, so macOS stops it the first time a reader opens a copy from a browser.
With a certificate, and after Apple's automatic malware check (notarisation), macOS only asks once whether to open an app
from the internet, with an **Open** button.

`mac-app.yml` is ready for this. It stays off while the repository has no secret called `APPLE_CERTIFICATE`.

## Switch it on

You need a Mac and a paid membership of the [Apple Developer Program](https://developer.apple.com/programs/enroll/),
99 USD a year. If you join as an individual, macOS can show your legal name as the developer.

1. In Keychain Access, choose **Certificate Assistant**, then **Request a Certificate From a Certificate Authority**. Enter your email address, choose **Saved to disk** and save the file.
2. On [Certificates](https://developer.apple.com/account/resources/certificates/add), choose **Developer ID Application**, upload that file and download the certificate.
3. Open the certificate, so that it goes into your login keychain.
4. In Keychain Access, open **My Certificates**. Hold Control, click the certificate, choose **Export**, and save it as `cho.p12` with a new password.
5. In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api), under **Team Keys**, create a key with the role **Developer**. Download it. Apple lets you do that only once.
6. Add the five secrets. Each command asks for the value, or reads it from the file:

```bash
openssl base64 -A -in cho.p12 | gh secret set APPLE_CERTIFICATE --repo gadski/cho
gh secret set APPLE_CERTIFICATE_PASSWORD --repo gadski/cho
gh secret set APPLE_API_ISSUER --repo gadski/cho          # the Issuer ID above the list of keys
gh secret set APPLE_API_KEY --repo gadski/cho             # the Key ID in the list
gh secret set APPLE_API_KEY_FILE --repo gadski/cho < AuthKey_XXXXXXXXXX.p8
```

7. Keep `cho.p12`, its password and the `.p8` file in your backup, and delete them from Downloads.
8. Run **Mac app** on `main` from the Actions tab. This signs cho, but publishes nothing while the version stays the same.
   The step "Sign the app and let Apple check it" must pass. The first check by Apple can take longer than later ones.
9. In the README, replace steps 3 to 5 under **Install** with "Open cho and click **Open**". Remove the part about the command if you no longer want it.
10. Raise the version to publish it.

The install window and the text of the release change by themselves.

## What stays the same

- Updates from inside cho. They are signed with the separate key described in [ARCHITECTURE.md](ARCHITECTURE.md#updates), and an installed cho without
  a certificate accepts a signed one.
- Pull requests. Their builds never get the certificate.

If the membership ends, versions that Apple has already checked still open. New ones can't be checked until you renew.
To switch signing off, delete the secret `APPLE_CERTIFICATE`.
