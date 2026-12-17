# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.8.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "8b8846e3d074b78f95828ed381e4be246d965f85ece4fadb54bb31ccac1ddbb5"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "3424a8c71d3a0363f8ff40b4313e378b0c887705ea82263fa694d864f00bcf32"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version, shell_output("#{bin}/presentlib --version")
  end
end
