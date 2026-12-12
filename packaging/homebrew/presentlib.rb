class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.4.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "c7a84397b4e1865800e8409b054465e8328b274127548e358b3bdfb2aeb5ca48"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "c0b691263c986e1c4dab09ad7b5a2206185c1d01e55bd644e8150259b75dbb0a"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match "presentlib", shell_output("#{bin}/presentlib --version")
  end
end
