class Whygit < Formula
  desc "Explain why code changed with 8-language git history analysis"
  homepage "https://github.com/n44897162-eng/whygit"
  version "0.7.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-aarch64-apple-darwin.tar.gz"
      sha256 "2e899f3c156241b5d3647e28e9c104b316dfa24dbf96d2527ecec06f7cdd9271"
    else
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-x86_64-apple-darwin.tar.gz"
      sha256 "8d8af0cb06a7f30c6f61262269f2b45e7627a5e718dd0a647587d51e759d55ad"
    end
  end

  on_linux do
    if Hardware::CPU.intel?
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "50bcef947fb76d60eaf31859c5a7fcf982427acae137dc0e4dc55f8d80fdbec3"
    else
      odie "whygit provides Linux binaries for x86_64 only"
    end
  end

  livecheck do
    url :stable
    strategy :github_latest
  end

  def install
    bin.install "whygit"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/whygit --version")
  end
end
