# Contributing to cho

Thank you for helping. Bug reports, ideas and code are all welcome.

## Report a bug or suggest something

[Open an issue](https://github.com/gadski/cho/issues/new/choose) and pick a form. For a security problem, follow [SECURITY.md](SECURITY.md) instead, so that it stays private until it is fixed.

## Change the code

For anything larger than a small fix, open an issue first, so that nobody does work that does not fit.

1. Set up cho as described under [Build it yourself](README.md#build-it-yourself).
2. Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). It explains how cho is built and lists the rules that are easy to break, such as never sending unread text to the chat.
3. Make your change on a branch, with a test where one makes sense.
4. Run the checks:

   ```bash
   cargo test -p cho-core -p cho-ai
   npm --prefix ui run check && npm --prefix ui test
   ```

5. Open a pull request that says what changes for the reader and how you checked it. For a visible change, add a screenshot.

The tests need no Claude account and no API key. They use a stand-in.

## Please keep out of the repository

- Books you do not have the right to share. For screenshots and tests, use a text in the public domain.
- API keys, and your own library or conversations.

By contributing, you agree that your work is shared under the [MIT licence](LICENSE).
