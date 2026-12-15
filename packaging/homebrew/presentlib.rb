# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.7.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "0eeca37d4449e2e2c335934d2057b7f312ce83eb53ab28ccde7a05bb6768ca52"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "73e46a4f472e155bbe0c08fd9c4d83e5e1b89dd030afeac3e258aca4e67efb58"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version, shell_output("#{bin}/presentlib --version")
  end
end
