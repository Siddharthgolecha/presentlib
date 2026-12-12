class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.3.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "d52af35627cded183fc3a87a4a0e42a1f67bca368b0f7775eb83ba9ef3961649"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "d9c7d1288d2fc93c63fc8a42485c29f2f85482853db6047c92d2c5637fcdf63e"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match "presentlib", shell_output("#{bin}/presentlib --version")
  end
end
