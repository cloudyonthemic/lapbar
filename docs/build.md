# Build it yourself

You need a Mac, Xcode’s command line tools and [rustup](https://rustup.rs). The right Rust version installs itself.

```sh
git clone https://github.com/cloudyonthemic/lapbar
cd lapbar
./build.sh          # build/Lapbar.app, as small as it gets (takes a few minutes)
./build.sh quick    # the same app, built faster
./build.sh icon     # draws assets/AppIcon.icns again
./release.sh        # build/release/Lapbar.dmg
```

macOS ties the Accessibility permission to the signature. The app is signed ad hoc, so each build needs the permission again. If you have a certificate, `SIGN_ID="Apple Development: …" ./build.sh` keeps it.

## Test

```sh
cargo test          # the rules, without touching anything
./testing/run.sh    # the real app, a dummy shop, and a fake agent that tries every way in
```

The second takes about two minutes and needs Accessibility permission for your terminal. Quit Lapbar first. A few checks move the pointer, but only while nobody is using the Mac, and only over the test’s own window. The dummy shop buys, sends and deletes nothing.

The checks run one after another, because every running copy sees the same input.

That test uses a build with the feature `self-answering`, which answers questions without a person. `release.sh` refuses to ship one.

## The website

```sh
pip install -r site/requirements.txt
python3 site/build.py    # build/site, from site/ and docs/
```
