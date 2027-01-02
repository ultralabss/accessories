# Releasing a version

The program looks at the newest release of this repository. A release is a tag `v53.0.0` with two files,
`UltraAccessories.exe` and `update.txt`. A draft or a pre-release is not offered to anybody.

## Each version

1. In `platforms/windows/settings`: the version in `Cargo.toml` and `Cargo.lock`, and in `news.json` what is new, a sentence
   each in Slovak (`sk`) and English (`en`).
2. Merge it into `main`.
3. Actions, Release, Run workflow. It builds, waits for the approval of the environment `release`, signs, and makes a
   draft of the release.
4. Try the exe of the draft on a real Windows, then publish the draft. From then on everybody gets it within a day.

A version that turned out bad is not taken back: release a higher one. The program never goes to a lower version.

By hand, without Actions: `scripts/sign-update.sh UltraAccessories.exe 53.0.0 news.json key.pem update.txt`.

## The key

Whoever has the private key can put any program on the computers of all users. It never belongs into this repository, a
chat or a log.

- Made once, on a computer of the owner: `openssl genpkey -algorithm ed25519 -out key.pem`. Its public half is
  `openssl pkey -in key.pem -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'` and goes into
  `platforms/windows/settings/update.keys`.
- In GitHub it is the secret `UPDATE_KEY` of the environment `release` (Settings, Environments), not of the repository, with
  the owner as required reviewer and only the branch `main` allowed. A copy stays offline: without the key no installed
  program can ever be updated again.
- To change it: release a version, signed with the old key, whose `update.keys` has both. Later ones are signed with the
  new one, and the old line goes away once hardly anybody has the versions before.
