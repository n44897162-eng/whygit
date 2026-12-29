class Whygit < Formula
  desc "Intent-Native Version Control System — guard engineering intent against AI drift"
  homepage "https://github.com/n44897162-eng/whygit"
  version "0.7.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-aarch64-apple-darwin.tar.gz"
      sha256 "ba150c927812681e24bc0b82a6ebf9056b7fa6c561dc21bdf312e12c0b4e76b6"
    else
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-x86_64-apple-darwin.tar.gz"
      sha256 "ff3894c92755dddbb725d7f9431ef145824415824d51ceaf582108cd64ac8528"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "022662d935c69fa12b26e965130896551b54a00664454bd72fdb85d88c8e3f85"
    else
      url "https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/whygit-0.7.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "157729c285801dd0c28c47fba2d3d1d950ac73df7817008d3b448df46d567a77"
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
