# IN-TREE STRUCTURAL PROOF ONLY -- do not publish this formula to a tap yet.
# Both `url`s and both `sha256`s were mechanically renamed from the previous
# product name's `v0.1.0-proof1` release, and NO published release carries
# `open-build-*` macOS assets yet. Before any tap publish, update `version`,
# both `url`s and both `sha256`s together from the first real `open-build`
# release's `SHA256SUMS` (re-run `scripts/check-homebrew-formula.py` to
# cross-check them against the new sums and release metadata). The formula
# installs the prebuilt, ad-hoc-signed tarball -- there is no source build, no
# `head` and no `patch`.
class OpenBuild < Formula
  desc "DeepSeek-first terminal coding agent"
  homepage "https://github.com/coruairc/open-build"
  version "0.1.0-proof1"
  license "Apache-2.0"

  livecheck do
    skip "Prerelease-only proof tag; repoint manually when v0.1.0 is published."
  end

  on_macos do
    on_arm do
      url "https://github.com/coruairc/open-build/releases/download/v0.1.0-proof1/open-build-0.1.0-proof1-aarch64-apple-darwin.tar.gz"
      sha256 "2b61dfab870b397b49ed810f53e073714582e01dbf5c6f9d166656367c51324b"
    end

    on_intel do
      url "https://github.com/coruairc/open-build/releases/download/v0.1.0-proof1/open-build-0.1.0-proof1-x86_64-apple-darwin.tar.gz"
      sha256 "ffe0f3c5f76be9ee6fa2dff1d53c34de6dce66d3553a094ee62524f58f57b3a7"
    end
  end

  def install
    bin.install "open-build"
    bin.install_symlink "open-build" => "ob"
    # Deprecated one-release alias; prefer `ob`.
    bin.install_symlink "open-build" => "dsb"
    doc.install "LICENSE", "NOTICE", "THIRD-PARTY-NOTICES", "README.txt"
  end

  def caveats
    <<~EOS
      This build is ad-hoc signed and not notarized: it carries no Apple
      Developer ID signature and has not been through Apple's notarization
      service. A tarball fetched by `brew` (or `curl`) carries no quarantine
      attribute, so no Gatekeeper prompt is expected. A copy downloaded
      through a browser may be quarantined; clear it with:
        xattr -d com.apple.quarantine /path/to/open-build
    EOS
  end

  test do
    assert_match "open-build #{version}", shell_output("#{bin}/open-build --version")
    assert_match "open-build #{version}", shell_output("#{bin}/ob --version")
    assert_match "open-build #{version}", shell_output("#{bin}/dsb --version")
  end
end
