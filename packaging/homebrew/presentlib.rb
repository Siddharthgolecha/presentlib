# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.9.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "7de65f18fc552e646837260cbde982cc8d64f183289f0901643840e3af993e96"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "8fb4e07747923072f04a812b5d2a017019b174c3eeb0f9a0af0f8fe18454983c"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/presentlib --version")
  end
end
