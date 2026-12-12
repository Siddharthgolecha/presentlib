class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.4.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "28ef5dd4921469723cc8742544fdae3540d8cc69c9a124572132e32405bc753b"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "fbecf29902263de93888cac76e0a1879a22e600b5093098e77cae9bc732220d7"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match "presentlib", shell_output("#{bin}/presentlib --version")
  end
end
